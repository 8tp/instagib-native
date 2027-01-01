//! A picture in memory that is drawn like the window, and saved as a PNG.

use std::path::Path;

use crate::{Gpu, GpuError};

/// The bytes hold sRGB-encoded values. The UI draws through this view, so it
/// blends like a browser.
pub const ENCODED: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Target {
    pub texture: wgpu::Texture,
    /// The same bytes through the hardware's sRGB encoder. The scene draws
    /// here, so it blends and resolves in linear light.
    pub linear: wgpu::TextureView,
    pub encoded: wgpu::TextureView,
    pub size: (u32, u32),
}

impl Target {
    pub fn new(gpu: &Gpu, width: u32, height: u32) -> Target {
        Target::with_format(gpu, width, height, ENCODED)
    }

    /// `format` without sRGB, as `Presenter::format` gives it.
    pub fn with_format(gpu: &Gpu, width: u32, height: u32, format: wgpu::TextureFormat) -> Target {
        let size = (width.max(1), height.max(1));
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[format.add_srgb_suffix()],
            texture_binding_view_dimension: None,
        });
        let (linear, encoded) = views(&texture);
        Target { texture, linear, encoded, size }
    }

    /// The picture as RGBA rows, top first.
    pub fn read(&self, gpu: &Gpu) -> Result<Vec<u8>, GpuError> {
        let (width, height) = self.size;
        let row = width * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: padded as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None };
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            self.texture.size(),
        );
        let work = gpu.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        gpu.wait(work)?;
        let mapped = slice.get_mapped_range().map_err(|e| GpuError(format!("reading the picture: {e}")))?;
        let mut pixels = Vec::with_capacity((row * height) as usize);
        for line in mapped.chunks_exact(padded as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
        if self.texture.format().remove_srgb_suffix() == wgpu::TextureFormat::Bgra8Unorm {
            pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        }
        Ok(pixels)
    }

    pub fn save_png(&self, gpu: &Gpu, path: &Path) -> Result<(), GpuError> {
        let pixels = self.read(gpu)?;
        write_png(path, self.size, &pixels)
    }
}

/// The scene's view and the UI's view of one frame.
pub(crate) fn views(texture: &wgpu::Texture) -> (wgpu::TextureView, wgpu::TextureView) {
    let view =
        |format| texture.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
    let format = texture.format();
    (view(format.add_srgb_suffix()), view(format.remove_srgb_suffix()))
}

/// RGBA rows as a file.
pub fn write_png(path: &Path, size: (u32, u32), pixels: &[u8]) -> Result<(), GpuError> {
    write(path, size, pixels).map_err(|e| GpuError(format!("{}: {e}", path.display())))
}

fn write(path: &Path, size: (u32, u32), pixels: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, size.0, size.1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder.write_header()?.write_image_data(pixels)?;
    Ok(())
}
