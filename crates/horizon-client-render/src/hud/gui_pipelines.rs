//! GPU pass for custom 2D GUI pipelines (`GuiRenderPipeline`) and built-in animated `§z` chroma
//! text inside `HudRenderer`. Shares Group 0 (`HudRenderer::layout`) so draws bind either the
//! HUD atlas or any runtime `Picture`, and binds per-draw 64-byte `[f32; 16]` uniforms at
//! Group 1 via dynamic offsets.
use super::HudVertex;
use crate::gfx::hud_coverage::Pipeline;
use crate::gui_pipelines::{
    BuiltGuiPipeline, CHROMA_TEXT_WGSL, FRAGMENT_ENTRY, GuiPipelines, VERTEX_ENTRY,
};
use mod_api::PipelineBlend;

/// One 2D GUI pipeline draw's uniform data and optional sampled picture id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuiPipelineDraw {
    pub slot: u32,
    pub uniforms: [f32; 16],
    pub picture_id: Option<u64>,
}

/// GPU state held by `HudRenderer` for 2D mod pipelines and animated chroma text.
pub(super) struct GuiPipelinePass {
    pipeline_layout: wgpu::PipelineLayout,
    params_layout: wgpu::BindGroupLayout,
    params_buffer: wgpu::Buffer,
    params_group: wgpu::BindGroup,
    params_stride: u32,
    params_capacity: u32,
    params_scratch: Vec<u8>,
    chroma_pipeline: Pipeline,
    generation: u64,
    pipelines: Vec<Option<Pipeline>>,
    format: wgpu::TextureFormat,
    coverage: bool,
}

impl GuiPipelinePass {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        hud_layout: &wgpu::BindGroupLayout,
        coverage: bool,
    ) -> Self {
        let align = device.limits().min_uniform_buffer_offset_alignment.max(64);
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HUD GUI pipeline params"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(64),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HUD GUI pipeline"),
            bind_group_layouts: &[Some(hud_layout), Some(&params_layout)],
            ..Default::default()
        });
        let initial_slots = 64u32;
        let (params_buffer, params_group) =
            create_params_storage(device, &params_layout, align, initial_slots);
        let chroma_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HUD chroma text"),
            source: wgpu::ShaderSource::Wgsl(CHROMA_TEXT_WGSL.into()),
        });
        let attributes =
            wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4,3=>Float32,4=>Float32x2];
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some("HUD chroma text"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &chroma_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &chroma_shader,
                entry_point: Some("fs_chroma_text"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        };
        let chroma_pipeline = Pipeline::new(
            device,
            &desc,
            wgpu::ShaderSource::Wgsl(CHROMA_TEXT_WGSL.into()),
            coverage,
        )
        .expect("chroma text HUD pipeline");
        Self {
            pipeline_layout,
            params_layout,
            params_buffer,
            params_group,
            params_stride: align,
            params_capacity: initial_slots,
            params_scratch: Vec::new(),
            chroma_pipeline,
            generation: 0,
            pipelines: Vec::new(),
            format,
            coverage,
        }
    }

    fn compile(&self, device: &wgpu::Device, built: &BuiltGuiPipeline) -> Result<Pipeline, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Mod GUI pipeline"),
            source: wgpu::ShaderSource::Wgsl(built.shader.as_str().into()),
        });
        let attributes =
            wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x2,2=>Unorm8x4,3=>Float32,4=>Float32x2];
        let blend = match built.blend {
            PipelineBlend::Additive => wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
            _ => wgpu::BlendState::ALPHA_BLENDING,
        };
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some("Mod GUI pipeline"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(VERTEX_ENTRY),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HudVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(FRAGMENT_ENTRY),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        };
        let built_pipe = Pipeline::new(
            device,
            &desc,
            wgpu::ShaderSource::Wgsl(built.shader.as_str().into()),
            self.coverage,
        );
        let internal = pollster::block_on(internal.pop());
        let validation = pollster::block_on(validation.pop());
        if let Some(error) = internal.or(validation) {
            return Err(error.to_string());
        }
        built_pipe.ok_or_else(|| "HUD coverage pipeline build failed".to_owned())
    }

    pub(super) fn build_pipelines(
        &mut self,
        device: &wgpu::Device,
        set: &GuiPipelines,
    ) -> Result<(), String> {
        if set.generation() == self.generation {
            return Ok(());
        }
        let mut refused = Vec::new();
        let compiled: Vec<_> = set
            .built()
            .iter()
            .enumerate()
            .map(|(slot, built)| {
                let built = built.as_ref()?;
                self.compile(device, built)
                    .map_err(|error| refused.push((slot, built, error)))
                    .ok()
            })
            .collect();
        let required: Vec<_> = refused
            .iter()
            .filter(|(_, built, _)| !built.optional)
            .map(|(_, built, error)| {
                format!(
                    "required gui pipeline {} from mod {} failed GPU build: {error}",
                    built.id, built.owner
                )
            })
            .collect();
        if !required.is_empty() {
            return Err(required.join("; "));
        }
        for (slot, built, error) in refused {
            if set.invalidate(slot) {
                log::warn!(
                    "Horizon: gui pipeline {} from mod {} failed GPU build: {error}",
                    built.id,
                    built.owner
                );
            }
        }
        for (slot, pipe) in compiled.iter().enumerate() {
            if pipe.is_some() {
                set.revalidate(slot);
            }
        }
        self.generation = set.generation();
        self.pipelines = compiled;
        Ok(())
    }

    /// Uploads slot 0 (`chroma_uniform`) and slots `1..=draws.len()` into the dynamic uniform
    /// buffer before the HUD render pass begins.
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut crate::gfx::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        chroma_uniform: [f32; 16],
        draws: &[GuiPipelineDraw],
    ) {
        let needed = (draws.len() as u32).saturating_add(1);
        if needed > self.params_capacity {
            let cap = needed.next_power_of_two();
            let (buffer, group) =
                create_params_storage(device, &self.params_layout, self.params_stride, cap);
            self.params_buffer = buffer;
            self.params_group = group;
            self.params_capacity = cap;
        }
        let stride = self.params_stride as usize;
        let total_bytes = needed as usize * stride;
        self.params_scratch.clear();
        self.params_scratch.resize(total_bytes, 0);
        self.params_scratch[..64].copy_from_slice(bytemuck::cast_slice(&chroma_uniform));
        for (i, draw) in draws.iter().enumerate() {
            let offset = (i + 1) * stride;
            self.params_scratch[offset..offset + 64]
                .copy_from_slice(bytemuck::cast_slice(&draw.uniforms));
        }
        uploads.buffer(encoder, &self.params_buffer, 0, &self.params_scratch);
    }

    pub(super) fn draw_chroma(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        range: std::ops::Range<u32>,
        coverage: bool,
    ) {
        pass.set_bind_group(1, &self.params_group, &[0]);
        pass.set_pipeline(self.chroma_pipeline.get(coverage));
        pass.draw(range, 0..1);
    }

    pub(super) fn draw_pipeline(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        draw_index: u32,
        slot: u32,
        range: std::ops::Range<u32>,
        coverage: bool,
    ) {
        let Some(Some(pipe)) = self.pipelines.get(slot as usize) else {
            return;
        };
        let Some(offset) = draw_index
            .checked_add(1)
            .and_then(|i| i.checked_mul(self.params_stride))
        else {
            return;
        };
        pass.set_bind_group(1, &self.params_group, &[offset]);
        pass.set_pipeline(pipe.get(coverage));
        pass.draw(range, 0..1);
    }
}

fn create_params_storage(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    stride: u32,
    slots: u32,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("HUD GUI pipeline params"),
        size: u64::from(stride) * u64::from(slots.max(1)),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("HUD GUI pipeline params"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffer,
                offset: 0,
                size: wgpu::BufferSize::new(64),
            }),
        }],
    });
    (buffer, group)
}
