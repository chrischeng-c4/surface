use wgpu::{
    Buffer, CommandEncoderDescriptor, Device, Extent3d, Origin3d, Queue, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect,
};

/// Writes the data of [`TextRenderer::prepare_with_upload`](crate::TextRenderer::prepare_with_upload)
/// to the GPU. The writes must take effect in the order of the calls, and
/// before the text is drawn. The atlas remembers what was written, so a write
/// must not be lost when a frame fails later.
pub trait Upload {
    /// Write vertices to the start of `buffer`.
    fn write_buffer(&mut self, buffer: &Buffer, data: &[u8]);

    /// Write a glyph of `size` pixels at `origin`. The rows of `data` have no
    /// padding. They have the format of the texture.
    fn write_texture(&mut self, texture: &Texture, origin: [u32; 2], size: [u32; 2], data: &[u8]);

    /// Copy the first `size` by `size` pixels of an atlas to the same place in
    /// the larger atlas that replaces it.
    fn copy_texture(&mut self, from: &Texture, to: &Texture, size: u32);
}

/// Writes with the queue, which creates a staging buffer for every write.
pub(crate) struct QueueUpload<'a> {
    pub device: &'a Device,
    pub queue: &'a Queue,
}

impl Upload for QueueUpload<'_> {
    fn write_buffer(&mut self, buffer: &Buffer, data: &[u8]) {
        self.queue.write_buffer(buffer, 0, data);
    }

    fn write_texture(&mut self, texture: &Texture, origin: [u32; 2], size: [u32; 2], data: &[u8]) {
        let [width, height] = size;
        let bytes_per_pixel = texture.format().block_copy_size(None).unwrap();
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: Origin3d {
                    x: origin[0],
                    y: origin[1],
                    z: 0,
                },
                aspect: TextureAspect::All,
            },
            data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * bytes_per_pixel),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn copy_texture(&mut self, from: &Texture, to: &Texture, size: u32) {
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(
            from.as_image_copy(),
            to.as_image_copy(),
            Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        // The writes of the queue before this submit take effect first.
        self.queue.submit(Some(encoder.finish()));
    }
}
