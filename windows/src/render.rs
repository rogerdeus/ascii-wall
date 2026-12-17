//! Desenho pela placa de vídeo (wgpu). O Windows 11 mais novo só mostra, atrás dos ícones,
//! janelas que se apresentam pela GPU; o desenho antigo (GDI) fica invisível ali.
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::num::NonZeroIsize;

const SHADER: &str = r#"
struct Saida {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Saida {
    var cantos = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    let c = cantos[i];
    var s: Saida;
    s.pos = vec4<f32>(c, 0.0, 1.0);
    s.uv = vec2<f32>((c.x + 1.0) * 0.5, (1.0 - c.y) * 0.5);
    return s;
}

@group(0) @binding(0) var imagem: texture_2d<f32>;
@group(0) @binding(1) var amostra: sampler;

@fragment
fn fs(e: Saida) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(imagem, amostra, e.uv).rgb, 1.0);
}
"#;

pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    grupo: wgpu::BindGroup,
    textura: wgpu::Texture,
    subida: wgpu::Buffer, // área fixa onde cada quadro é escrito antes de ir para a textura
    linha: u32,           // bytes por linha na área de subida (múltiplo de 256)
    w: u32,
    h: u32,
    nome: String,
}

impl Gpu {
    /// Cria a superfície de desenho na janela `hwnd` (w x h pixels).
    pub fn nova(hwnd: isize, w: u32, h: u32) -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });
        let alvo = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
            raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(
                NonZeroIsize::new(hwnd).ok_or("janela inválida")?,
            )),
        };
        let surface = unsafe { instance.create_surface_unsafe(alvo) }
            .map_err(|e| format!("superfície: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
        }))
        .ok_or("nenhuma placa de vídeo compatível")?;
        let nome = adapter.get_info().name;
        let (device, queue) =
            pollster::block_on(adapter.request_device(
                &wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() },
                None,
            ))
                .map_err(|e| format!("dispositivo: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        // formato sem correção de gama: o desenho já está nas cores finais
        let formato = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or("a superfície não tem formatos")?;
        surface.configure(
            &device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: formato,
                width: w,
                height: h,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
                view_formats: vec![],
            },
        );

        let tamanho = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let textura = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: tamanho,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let vista = textura.create_view(&wgpu::TextureViewDescriptor::default());
        let amostra = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let layout_grupo = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let grupo = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout_grupo,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&vista) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&amostra) },
            ],
        });
        let modulo = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout_grupo],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &modulo,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &modulo,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(formato.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let linha = (w * 4 + 255) / 256 * 256;
        let subida = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: linha as u64 * h as u64,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        Ok(Gpu { surface, device, queue, pipeline, grupo, textura, subida, linha, w, h, nome })
    }

    pub fn nome(&self) -> &str {
        &self.nome
    }

    /// Mostra um quadro: `buf` tem `w * h * 4` bytes, na ordem B, G, R, X.
    pub fn mostrar(&self, buf: &[u8]) {
        // espera a placa terminar de usar a área, abre para escrita e copia o quadro
        self.subida.slice(..).map_async(wgpu::MapMode::Write, |r| {
            let _ = r;
        });
        self.device.poll(wgpu::Maintain::Wait);
        {
            let mut vista = self.subida.slice(..).get_mapped_range_mut();
            let (curta, longa) = ((self.w * 4) as usize, self.linha as usize);
            for (y, origem) in buf.chunks_exact(curta).enumerate() {
                vista[y * longa..y * longa + curta].copy_from_slice(origem);
            }
        }
        self.subida.unmap();
        let Ok(quadro) = self.surface.get_current_texture() else { return };
        let vista = quadro.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut comandos = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        comandos.copy_buffer_to_texture(
            wgpu::ImageCopyBuffer {
                buffer: &self.subida,
                layout: wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(self.linha), rows_per_image: Some(self.h) },
            },
            wgpu::ImageCopyTexture {
                texture: &self.textura,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
        {
            let mut passo = comandos.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &vista,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            passo.set_pipeline(&self.pipeline);
            passo.set_bind_group(0, &self.grupo, &[]);
            passo.draw(0..3, 0..1);
        }
        self.queue.submit(std::iter::once(comandos.finish()));
        quadro.present();
    }
}
