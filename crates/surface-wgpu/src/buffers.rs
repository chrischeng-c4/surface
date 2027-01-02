//! GPU buffers kept between frames. A normal frame creates none (issue 583).
//!
//! `Queue::write_buffer` creates a staging buffer on every call, so frames do
//! not use it. They collect their bytes in [`Uploads`] and copy them from one
//! reused staging buffer. New glyphs go the same way, because
//! `Queue::write_texture` does the same (issue 586).
use std::sync::{Arc, Mutex};

const MIN_TARGET: u64 = 256;
const MIN_STAGING: u64 = 64 * 1024;
/// Free staging buffers kept after a burst of frames in flight.
const MAX_FREE_STAGING: usize = 3;
/// Direct3D 12 needs this start for a copy to a texture
/// (`D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT`). wgpu 24 does not check it.
const GLYPH_ALIGNMENT: usize = 512;

/// Room for `len` bytes and more: the next power of two, at least `min`,
/// within the device's largest buffer.
fn capacity(len: u64, min: u64, max: u64) -> u64 {
    len.max(min).next_power_of_two().min(max).max(len)
}

/// A buffer for one use in a frame. It grows and never shrinks.
#[derive(Default)]
pub(super) struct Target(Option<wgpu::Buffer>);

impl Target {
    /// Queue `data` for the start of this buffer. Also report whether the
    /// buffer is new, so that bindings to the old one can be remade.
    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut Uploads,
        label: &'static str,
        usage: wgpu::BufferUsages,
        data: &[u8],
    ) -> (wgpu::Buffer, bool) {
        let len = data.len() as u64;
        let grown = self.0.as_ref().is_none_or(|buffer| buffer.size() < len);
        if grown {
            uploads.created += 1;
            #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
            {
                uploads.profile.target_created += 1;
            }
            self.0 = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: capacity(len, MIN_TARGET, device.limits().max_buffer_size),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.0.clone().expect("buffer created above");
        uploads.write(&buffer, data);
        (buffer, grown)
    }
}

struct Copy {
    target: wgpu::Buffer,
    offset: u64,
    size: u64,
}

/// Append the rows of a glyph with the padding that a copy to a texture needs.
/// Return where they start and the bytes of a padded row.
fn append_glyph(bytes: &mut Vec<u8>, data: &[u8], row: usize) -> (u64, u32) {
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
    let start = bytes.len().next_multiple_of(GLYPH_ALIGNMENT);
    bytes.resize(start, 0);
    for line in data.chunks_exact(row) {
        bytes.extend_from_slice(line);
        bytes.resize(bytes.len() + padded - row, 0);
    }
    (start as u64, padded as u32)
}

fn square(size: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    }
}

/// A change of a glyph atlas.
enum AtlasCopy {
    Glyph {
        atlas: wgpu::Texture,
        origin: [u32; 2],
        size: [u32; 2],
        offset: u64,
        bytes_per_row: u32,
    },
    Grow {
        from: wgpu::Texture,
        to: wgpu::Texture,
        size: u32,
    },
}

/// Per-frame GPU upload counters and timings (behind `frame-profile`).
#[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
#[derive(Clone, Debug, Default)]
pub(super) struct UploadProfile {
    pub(super) buffer_writes: u64,
    pub(super) buffer_bytes: u64,
    pub(super) glyph_writes: u64,
    /// Staged glyph bytes including 256-byte row alignment and 512-byte start alignment.
    pub(super) glyph_bytes: u64,
    pub(super) atlas_grows: u64,
    pub(super) staging_created: u64,
    pub(super) target_created: u64,
    pub(super) staging_copy_ns: u64,
    pub(super) record_encode_ns: u64,
}

/// The bytes of one frame, and the staging buffers that carry them. A staging
/// buffer is used again only after the GPU is done with its frame.
#[derive(Default)]
pub(super) struct Uploads {
    bytes: Vec<u8>,
    copies: Vec<Copy>,
    /// New glyphs and atlas growth, in order, and the bytes of the glyphs. The
    /// atlas remembers them, so they stay here until a frame is submitted.
    atlas_copies: Vec<AtlasCopy>,
    glyph_bytes: Vec<u8>,
    free: Vec<wgpu::Buffer>,
    sent: Option<wgpu::Buffer>,
    returned: Arc<Mutex<Vec<wgpu::Buffer>>>,
    /// Target and staging buffers created so far.
    pub(super) created: u64,
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    pub(super) profile: UploadProfile,
}

impl Uploads {
    #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
    pub(super) fn take_profile(&mut self) -> UploadProfile {
        std::mem::take(&mut self.profile)
    }

    /// Forget the buffer data of a frame that failed, and take back finished
    /// staging buffers. This does not wait for the GPU.
    pub(super) fn begin(&mut self, device: &wgpu::Device) {
        self.bytes.clear();
        self.copies.clear();
        // A frame that failed after `record` was never submitted, so its
        // staging buffer is free to map now.
        self.map_again();
        device.poll(wgpu::Maintain::Poll);
        let mut returned = self.returned.lock().unwrap_or_else(|e| e.into_inner());
        self.free.append(&mut returned);
        // Keep the largest: they hold the most frames.
        self.free
            .sort_unstable_by_key(|buffer| std::cmp::Reverse(buffer.size()));
        self.free.truncate(MAX_FREE_STAGING);
    }

    /// Queue a copy of `data` to the start of `target`. Each target is written
    /// once in a frame.
    pub(super) fn write(&mut self, target: &wgpu::Buffer, data: &[u8]) {
        let size = data.len() as u64;
        debug_assert!(size.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT));
        if size == 0 {
            return;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.buffer_writes += 1;
            self.profile.buffer_bytes += size;
        }
        self.copies.push(Copy {
            target: target.clone(),
            offset: self.bytes.len() as u64,
            size,
        });
        self.bytes.extend_from_slice(data);
    }

    /// Record the copies. Call this before the first pass of the frame.
    pub(super) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        if self.copies.is_empty() && self.atlas_copies.is_empty() {
            return;
        }
        // The buffer data comes after the glyphs.
        let start = self
            .glyph_bytes
            .len()
            .next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT as usize);
        let len = (start + self.bytes.len()) as u64;
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let copy_start = std::time::Instant::now();
        // The smallest free buffer that holds the frame.
        let fit = (0..self.free.len())
            .filter(|&i| self.free[i].size() >= len)
            .min_by_key(|&i| self.free[i].size());
        let staging = match fit {
            Some(index) => self.free.swap_remove(index),
            None => {
                // Free buffers that are now too small are released.
                self.free.clear();
                self.created += 1;
                #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
                {
                    self.profile.staging_created += 1;
                }
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Surface frame staging"),
                    size: capacity(len, MIN_STAGING, device.limits().max_buffer_size),
                    usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                })
            }
        };
        if len > 0 {
            let mut mapped = staging.slice(..len).get_mapped_range_mut();
            mapped[..self.glyph_bytes.len()].copy_from_slice(&self.glyph_bytes);
            mapped[start..].copy_from_slice(&self.bytes);
        }
        staging.unmap();
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.staging_copy_ns += copy_start.elapsed().as_nanos() as u64;
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let encode_start = std::time::Instant::now();
        for copy in &self.atlas_copies {
            copy.record(&staging, encoder);
        }
        for copy in self.copies.drain(..) {
            let offset = start as u64 + copy.offset;
            encoder.copy_buffer_to_buffer(&staging, offset, &copy.target, 0, copy.size);
        }
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.record_encode_ns += encode_start.elapsed().as_nanos() as u64;
        }
        self.sent = Some(staging);
        self.bytes.clear();
    }

    /// The frame was submitted: forget its atlas changes, and map the staging
    /// buffer again once the GPU is done with it.
    pub(super) fn recall(&mut self) {
        self.atlas_copies.clear();
        self.glyph_bytes.clear();
        self.map_again();
    }

    fn map_again(&mut self) {
        let Some(staging) = self.sent.take() else {
            return;
        };
        let returned = self.returned.clone();
        let buffer = staging.clone();
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Write, move |result| {
                if result.is_ok() {
                    returned
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(buffer);
                }
            });
    }
}

impl glyphon::Upload for Uploads {
    fn write_buffer(&mut self, buffer: &wgpu::Buffer, data: &[u8]) {
        self.write(buffer, data);
    }

    fn write_texture(
        &mut self,
        texture: &wgpu::Texture,
        origin: [u32; 2],
        size: [u32; 2],
        data: &[u8],
    ) {
        let pixel = texture
            .format()
            .block_copy_size(None)
            .expect("an atlas has a color format");
        let row = (size[0] * pixel) as usize;
        let data = &data[..row * size[1] as usize];
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        let before_len = self.glyph_bytes.len();
        let (offset, bytes_per_row) = append_glyph(&mut self.glyph_bytes, data, row);
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.glyph_writes += 1;
            self.profile.glyph_bytes += (self.glyph_bytes.len() - before_len) as u64;
        }
        self.atlas_copies.push(AtlasCopy::Glyph {
            atlas: texture.clone(),
            origin,
            size,
            offset,
            bytes_per_row,
        });
    }

    fn copy_texture(&mut self, from: &wgpu::Texture, to: &wgpu::Texture, size: u32) {
        #[cfg(all(feature = "frame-profile", not(target_arch = "wasm32")))]
        {
            self.profile.atlas_grows += 1;
        }
        self.atlas_copies.push(AtlasCopy::Grow {
            from: from.clone(),
            to: to.clone(),
            size,
        });
    }
}

impl AtlasCopy {
    fn record(&self, staging: &wgpu::Buffer, encoder: &mut wgpu::CommandEncoder) {
        match self {
            Self::Glyph {
                atlas,
                origin,
                size,
                offset,
                bytes_per_row,
            } => encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: staging,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: *offset,
                        bytes_per_row: Some(*bytes_per_row),
                        rows_per_image: None,
                    },
                },
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: origin[0],
                        y: origin[1],
                        z: 0,
                    },
                    ..atlas.as_image_copy()
                },
                wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
            ),
            Self::Grow { from, to, size } => encoder.copy_texture_to_texture(
                from.as_image_copy(),
                to.as_image_copy(),
                square(*size),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{append_glyph, capacity, square, Target, Uploads};
    use glyphon::Upload;

    #[test]
    fn glyph_rows_are_padded_and_start_where_every_backend_can_copy() {
        let mut bytes = Vec::new();
        // Three rows of 5 bytes, then two rows of 300 bytes.
        let small: Vec<u8> = (1..=15).collect();
        let wide: Vec<u8> = (0..600).map(|i| (i % 251) as u8).collect();
        assert_eq!(append_glyph(&mut bytes, &small, 5), (0, 256));
        assert_eq!(bytes.len(), 768);
        assert_eq!(append_glyph(&mut bytes, &wide, 300), (1024, 512));
        assert_eq!(bytes.len(), 2048);
        for row in 0..3 {
            assert_eq!(bytes[row * 256..][..5], small[row * 5..][..5]);
            assert!(bytes[row * 256 + 5..][..251].iter().all(|&byte| byte == 0));
        }
        for row in 0..2 {
            assert_eq!(bytes[1024 + row * 512..][..300], wide[row * 300..][..300]);
        }
    }

    /// Color glyphs have 4 bytes for each pixel. No bundled font has them.
    #[test]
    #[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
    fn gpu_offscreen_color_glyphs_keep_their_bytes_when_the_atlas_grows() {
        const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
        pollster::block_on(async {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                ..Default::default()
            });
            let adapter = crate::Renderer::request(&instance, None)
                .await
                .expect("native GPU adapter is required");
            let (device, queue) = adapter
                .request_device(&Default::default(), None)
                .await
                .unwrap();
            let atlas = |size| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: square(size),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
            };
            let glyph = |width: u32, height: u32, seed: u32| -> Vec<u8> {
                (0..width * height * 4)
                    .map(|i| ((i * 7 + seed) % 255) as u8 + 1)
                    .collect()
            };
            let (small, large) = (atlas(64), atlas(128));
            let mut uploads = Uploads::default();
            // The second glyph takes a place of the first one, and the last is
            // written after the growth.
            let glyphs = [
                (&small, [3, 5], [13, 9], glyph(13, 9, 1)),
                (&small, [3, 5], [7, 4], glyph(7, 4, 90)),
                (&large, [40, 70], [70, 3], glyph(70, 3, 200)),
            ];
            for (index, (texture, origin, size, data)) in glyphs.iter().enumerate() {
                if index == 2 {
                    uploads.copy_texture(&small, &large, 64);
                }
                uploads.write_texture(texture, *origin, *size, data);
            }
            let mut expected = vec![0; 128 * 128 * 4];
            for (_, [x, y], [width, height], data) in &glyphs {
                for line in 0..*height {
                    let row = (*width * 4) as usize;
                    let at = (((y + line) * 128 + x) * 4) as usize;
                    expected[at..at + row].copy_from_slice(&data[line as usize * row..][..row]);
                }
            }

            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: expected.len() as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            uploads.record(&device, &mut encoder);
            encoder.copy_texture_to_buffer(
                large.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(128 * 4),
                        rows_per_image: None,
                    },
                },
                square(128),
            );
            queue.submit(Some(encoder.finish()));
            uploads.recall();
            readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::Maintain::Wait);
            assert!(readback.slice(..).get_mapped_range()[..] == expected);
            // One staging buffer, and nothing left for the next frame.
            assert_eq!(uploads.created, 1);
            assert!(uploads.atlas_copies.is_empty() && uploads.glyph_bytes.is_empty());
        });
    }

    #[test]
    #[ignore = "requires a native GPU; run explicitly, never skip a missing adapter"]
    fn gpu_offscreen_a_burst_of_frames_keeps_few_free_staging_buffers() {
        pollster::block_on(async {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::PRIMARY,
                ..Default::default()
            });
            let adapter = crate::Renderer::request(&instance, None)
                .await
                .expect("native GPU adapter is required");
            let (device, queue) = adapter
                .request_device(&Default::default(), None)
                .await
                .unwrap();
            let (mut uploads, mut target) = (Uploads::default(), Target::default());
            // No `begin`, so no staging buffer comes back during the burst.
            for _ in 0..200 {
                target.upload(
                    &device,
                    &mut uploads,
                    "test",
                    wgpu::BufferUsages::VERTEX,
                    &[0; 16],
                );
                let mut encoder = device.create_command_encoder(&Default::default());
                uploads.record(&device, &mut encoder);
                queue.submit(Some(encoder.finish()));
                uploads.recall();
            }
            // One target and a staging buffer for each frame.
            assert_eq!(uploads.created, 201);
            device.poll(wgpu::Maintain::Wait);
            uploads.begin(&device);
            assert!(uploads.free.len() <= 3, "{} free", uploads.free.len());
        });
    }

    #[test]
    fn capacity_has_headroom_and_stays_within_the_device_limit() {
        assert_eq!(capacity(4, 256, 1 << 28), 256);
        assert_eq!(capacity(257, 256, 1 << 28), 512);
        assert_eq!(capacity(512, 256, 1 << 28), 512);
        assert_eq!(capacity(600, 256, 700), 700);
        // A frame over the limit keeps its size, and wgpu reports it.
        assert_eq!(capacity(800, 256, 700), 800);
    }
}
