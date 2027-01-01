//! Draws without a window, for tests, the gallery and the bench.

use crate::gpu::{Reach, Renderer};
use crate::ui::Ui;

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Headless {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub renderer: Renderer,
}

/// A finished picture: RGBA, row by row.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Headless {
    /// `None` when the machine has no usable GPU.
    pub fn new() -> Option<Headless> {
        let mut how = wgpu::InstanceDescriptor::new_without_display_handle();
        // Tests open several GPUs side by side, and the Vulkan loader crashes when
        // one thread names an object while another opens a GPU: so nothing gets a name.
        how.flags |= wgpu::InstanceFlags::DISCARD_HAL_LABELS;
        let instance = wgpu::Instance::new(how);
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
        let renderer = Renderer::new(&device, FORMAT);
        Some(Headless {
            device,
            queue,
            renderer,
        })
    }

    pub fn target(&self, width: u32, height: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Draws the UI's current frame over `clear` and reads it back.
    pub fn draw(&mut self, ui: &mut Ui, clear: crate::color::Color) -> Picture {
        let [w, h] = ui.window_px();
        let texture = self.target(w, h);
        let view = texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.renderer
            .prepare(&self.device, &self.queue, &mut encoder, ui);
        {
            let c = |v: f32| v as f64;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("headless"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: c(clear.r),
                            g: c(clear.g),
                            b: c(clear.b),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.renderer.render(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
        self.read(&texture)
    }

    /// Blurs what a UI draws and shows it behind glass from now on.
    pub fn set_backdrop(&mut self, scene: &mut Ui, reach: Reach) {
        // A renderer serves one `Ui`: the scene gets its own.
        let own = std::mem::replace(&mut self.renderer, Renderer::new(&self.device, FORMAT));
        let picture = self.draw(scene, crate::color::Color::BLACK);
        self.renderer = own;
        let texture = self.target(picture.width, picture.height);
        self.queue.write_texture(
            texture.as_image_copy(),
            &picture.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(picture.width * 4),
                rows_per_image: None,
            },
            texture.size(),
        );
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut blur = crate::gpu::Blur::new(&self.device, FORMAT);
        let view = blur
            .run(
                (&self.device, &self.queue),
                &mut encoder,
                &texture.create_view(&Default::default()),
                reach,
            )
            .clone();
        self.queue.submit([encoder.finish()]);
        self.renderer.set_backdrop(Some(&view));
    }

    pub fn read(&self, texture: &wgpu::Texture) -> Picture {
        let (w, h) = (texture.width(), texture.height());
        let row = (w * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("read back"));
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .expect("the GPU finishes");
        let mapped = buffer.slice(..).get_mapped_range().expect("mapped");
        let rgba = mapped
            .chunks(row as usize)
            .flat_map(|r| &r[..(w * 4) as usize])
            .copied()
            .collect();
        Picture {
            width: w,
            height: h,
            rgba,
        }
    }
}

impl Picture {
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), self.width, self.height);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&self.rgba).map_err(|e| e.to_string())
    }

    pub fn load(path: &std::path::Path) -> Result<Picture, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| e.to_string())?
            .to_rgba8();
        Ok(Picture {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[at],
            self.rgba[at + 1],
            self.rgba[at + 2],
            self.rgba[at + 3],
        ]
    }
}
