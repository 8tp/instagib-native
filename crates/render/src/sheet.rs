//! A clear picture of its own that something is drawn into, and that is then laid over what is there.

use aim_gpu::Gpu;

use crate::make::{DEPTH, LIGHT, group, shader, target};

/// With as many samples as the rest. Only the finished picture is kept in memory: the samples never leave the
/// card's own.
pub(crate) struct Sheet {
    pub size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    light: wgpu::TextureView,
    group: wgpu::BindGroup,
    several: bool,
}

impl Sheet {
    pub fn new(gpu: &Gpu, read: &wgpu::BindGroupLayout, size: (u32, u32), samples: u32) -> Sheet {
        let light = target(gpu, "page", size, LIGHT, 1);
        let once = |format| {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("page samples"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        let several = samples > 1;
        let color = if several { once(LIGHT) } else { light.clone() };
        let group = group(gpu, "page", read, &[wgpu::BindingResource::TextureView(&light)]);
        Sheet { size, color, depth: once(DEPTH), light, group, several }
    }

    /// Empty, to be drawn into.
    pub fn begin<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("on a page"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                depth_slice: None,
                resolve_target: self.several.then_some(&self.light),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: if self.several { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }

    /// Over what `to` shows, which takes encoded bytes: this part of it, in pixels. `load`: what is there first.
    pub fn lay(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        over: &wgpu::RenderPipeline,
        [x, y, w, h]: [u32; 4],
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("page"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(over);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_scissor_rect(x, y, w, h);
        pass.draw(0..3, 0..1);
    }
}

/// How a sheet is laid over the rest: as in the web game's studio, or as a portrait.
pub(crate) fn overs(gpu: &Gpu, read: &wgpu::BindGroupLayout, format: wgpu::TextureFormat) -> [wgpu::RenderPipeline; 2] {
    let blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    ["studio", "portrait"].map(|entry| over(gpu, read, entry, format, blend))
}

/// By the name of its function in page.wgsl.
pub(crate) fn over(
    gpu: &Gpu,
    read: &wgpu::BindGroupLayout,
    entry: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let code = shader(gpu, "page", &[include_str!("shaders/film.wgsl"), include_str!("shaders/page.wgsl")]);
    let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("page"),
        bind_group_layouts: &[Some(read)],
        immediate_size: 0,
    });
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("page"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &code,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &code,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
