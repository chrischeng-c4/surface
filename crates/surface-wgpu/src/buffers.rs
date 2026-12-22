//! GPU buffers kept between frames. A normal frame creates none (issue 583).
//!
//! `Queue::write_buffer` creates a staging buffer on every call, so frames do
//! not use it. They collect their bytes in [`Uploads`] and copy them from one
//! reused staging buffer.
use std::sync::{Arc, Mutex};

const MIN_TARGET: u64 = 256;
const MIN_STAGING: u64 = 64 * 1024;
/// Free staging buffers kept after a burst of frames in flight.
const MAX_FREE_STAGING: usize = 3;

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

/// The bytes of one frame, and the staging buffers that carry them. A staging
/// buffer is used again only after the GPU is done with its frame.
#[derive(Default)]
pub(super) struct Uploads {
    bytes: Vec<u8>,
    copies: Vec<Copy>,
    free: Vec<wgpu::Buffer>,
    sent: Option<wgpu::Buffer>,
    returned: Arc<Mutex<Vec<wgpu::Buffer>>>,
    /// Target and staging buffers created so far.
    pub(super) created: u64,
}

impl Uploads {
    /// Forget a frame that failed, and take back finished staging buffers.
    /// This does not wait for the GPU.
    pub(super) fn begin(&mut self, device: &wgpu::Device) {
        self.bytes.clear();
        self.copies.clear();
        // A frame that failed after `record` was never submitted, so its
        // staging buffer is free to map now.
        self.recall();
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
        self.copies.push(Copy {
            target: target.clone(),
            offset: self.bytes.len() as u64,
            size,
        });
        self.bytes.extend_from_slice(data);
    }

    /// Record the copies. Call this before the first pass of the frame.
    pub(super) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        let len = self.bytes.len() as u64;
        if len == 0 {
            return;
        }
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
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Surface frame staging"),
                    size: capacity(len, MIN_STAGING, device.limits().max_buffer_size),
                    usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                })
            }
        };
        staging
            .slice(..len)
            .get_mapped_range_mut()
            .copy_from_slice(&self.bytes);
        staging.unmap();
        for copy in self.copies.drain(..) {
            encoder.copy_buffer_to_buffer(&staging, copy.offset, &copy.target, 0, copy.size);
        }
        self.sent = Some(staging);
        self.bytes.clear();
    }

    /// Map the staging buffer again once the GPU is done with it. Call this
    /// after the submit.
    pub(super) fn recall(&mut self) {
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

#[cfg(test)]
mod tests {
    use super::{capacity, Target, Uploads};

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
