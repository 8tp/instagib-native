//! Two pipelines no other part of the picture needs: one that makes what is there lighter or darker,
//! and one that draws thin lines.

use aim_gpu::Gpu;

use crate::make::{DEPTH, LIGHT};

pub struct Own<'a> {
    pub label: &'a str,
    pub groups: &'a [&'a wgpu::BindGroupLayout],
    pub shader: &'a wgpu::ShaderModule,
    pub entries: [&'a str; 2],
    pub vertex: wgpu::VertexBufferLayout<'a>,
    pub samples: u32,
    /// Lines instead of triangles, which cover what is behind them.
    pub lines: bool,
}

impl Own<'_> {
    /// Without `lines`: twice what is drawn, times what is there. A half leaves it as it is.
    pub fn build(self, gpu: &Gpu) -> wgpu::RenderPipeline {
        use wgpu::BlendFactor::{Dst, One, Src, Zero};
        let device = &gpu.device;
        let groups: Vec<_> = self.groups.iter().map(|g| Some(*g)).collect();
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.label),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let part = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let times = wgpu::BlendState { color: part(Dst, Src), alpha: part(Zero, One) };
        let near = wgpu::DepthBiasState { constant: 4, slope_scale: 4.0, clamp: 0.0 };
        let target = [Some(wgpu::ColorTargetState {
            format: LIGHT,
            blend: (!self.lines).then_some(times),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.shader,
                entry_point: Some(self.entries[0]),
                compilation_options: Default::default(),
                buffers: &[Some(self.vertex)],
            },
            primitive: wgpu::PrimitiveState {
                topology: if self.lines {
                    wgpu::PrimitiveTopology::LineList
                } else {
                    wgpu::PrimitiveTopology::TriangleList
                },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(self.lines),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: if self.lines { Default::default() } else { near },
            }),
            multisample: wgpu::MultisampleState { count: self.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: self.shader,
                entry_point: Some(self.entries[1]),
                compilation_options: Default::default(),
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
