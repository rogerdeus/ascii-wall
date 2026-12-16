//! Motor de papel de parede ASCII: mostra uma imagem na camada de fundo (Wayland).
mod arte;
mod efeitos;

use arte::{Grade, Opcoes};
use image::RgbaImage;
use std::time::{Duration, Instant};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
    Connection, QueueHandle,
};

struct Motor {
    registry: RegistryState,
    outputs: OutputState,
    shm: Shm,
    pool: SlotPool,
    camada: LayerSurface,
    imagem: RgbaImage,
    opcoes: Opcoes,
    grades: Vec<Grade>, // da mais grossa para a final
    etapa: usize,
    vida: Vec<i8>,
    cena: Vec<u8>,
    tempo: f32,
    glitch: u32, // quadros restantes
    glitch_y: u32,
    rng: u64,
    tamanho: (u32, u32),
    sair: bool,
}

impl Motor {
    fn sorteio(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    /// Alguns caracteres sorteiam um novo desvio de tom (-3 a +3).
    fn animar(&mut self) {
        let Some(fim) = self.grades.last() else { return };
        let total = (fim.colunas * fim.linhas) as usize;
        if self.vida.len() != total {
            self.vida = vec![0; total];
        }
        self.tempo += 1.0 / self.opcoes.fps as f32;
        if self.glitch > 0 {
            self.glitch -= 1;
        } else if self.sorteio() % 100 < self.opcoes.glitch {
            self.glitch = 4;
            self.glitch_y = (self.sorteio() % self.tamanho.1.max(1) as u64) as u32;
        }
        for i in 0..total {
            let r = self.sorteio();
            if r % 100 < self.opcoes.vida {
                self.vida[i] = ((r >> 8) % 7) as i8 - 3;
            }
        }
    }

    fn redesenhar(&mut self) {
        let (w, h) = self.tamanho;
        let (Some(grade), Some(fim)) = (self.grades.get(self.etapa), self.grades.last()) else { return };
        let celula = self.opcoes.celula;
        let area = (fim.colunas * celula, fim.linhas * celula);
        let (buffer, dados) = self
            .pool
            .create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Xrgb8888)
            .expect("falha ao criar o buffer");
        if self.etapa + 1 == self.grades.len() {
            if self.opcoes.crt {
                let mut cena = std::mem::take(&mut self.cena);
                cena.resize(dados.len(), 0);
                efeitos::desenhar(grade, area, &self.vida, &mut cena, w, h);
                let falha = (self.glitch > 0).then_some((self.glitch_y, 24));
                efeitos::crt(&cena, dados, w, h, self.tempo, self.opcoes.onda as f32, falha);
                self.cena = cena;
            } else {
                efeitos::desenhar(grade, area, &self.vida, dados, w, h);
            }
        } else {
            efeitos::desenhar(grade, area, &[], dados, w, h);
        }
        let sup = self.camada.wl_surface();
        sup.damage_buffer(0, 0, w as i32, h as i32);
        buffer.attach_to(sup).expect("falha ao anexar o buffer");
        self.camada.commit();
    }
}

impl LayerShellHandler for Motor {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.sair = true;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, cfg: LayerSurfaceConfigure, _: u32) {
        let (w, h) = cfg.new_size;
        if w == 0 || h == 0 {
            return;
        }
        self.tamanho = (w, h);
        self.grades = efeitos::tamanhos(self.opcoes.celula)
            .into_iter()
            .map(|celula| Grade::nova(&self.imagem, w, h, celula, &self.opcoes))
            .collect();
        self.redesenhar();
    }
}

impl CompositorHandler for Motor {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for Motor {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for Motor {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Motor {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_compositor!(Motor);
delegate_output!(Motor);
delegate_shm!(Motor);
delegate_layer!(Motor);
delegate_registry!(Motor);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (caminho, opcoes) = Opcoes::ler(std::env::args().skip(1))?;
    let mut imagem = image::open(&caminho)?.to_rgba8();
    // imagens enormes são reduzidas uma vez, para preparar os passos mais rápido
    if imagem.width() > 1280 || imagem.height() > 1280 {
        imagem = image::DynamicImage::ImageRgba8(imagem).thumbnail(1280, 1280).to_rgba8();
    }

    let conn = Connection::connect_to_env()?;
    let (globals, mut fila) = registry_queue_init(&conn)?;
    let qh = fila.handle();

    let compositor = CompositorState::bind(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;

    let superficie = compositor.create_surface(&qh);
    let camada = layer_shell.create_layer_surface(&qh, superficie, Layer::Background, Some("ascii-motor"), None);
    camada.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    camada.set_exclusive_zone(-1); // ocupa a tela toda, inclusive atrás da barra
    camada.commit();

    let mut motor = Motor {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        pool: SlotPool::new(1920 * 1080 * 4, &shm)?,
        shm,
        camada,
        imagem,
        opcoes,
        grades: Vec::new(),
        etapa: 0,
        vida: Vec::new(),
        cena: Vec::new(),
        tempo: 0.0,
        glitch: 0,
        glitch_y: 0,
        rng: 0x9E3779B97F4A7C15,
        tamanho: (0, 0),
        sair: false,
    };
    let mut proximo = Instant::now();
    while !motor.sair {
        if motor.etapa + 1 < motor.grades.len() {
            // revelando: espera, processa os eventos e desenha a próxima etapa
            fila.flush()?; // envia o quadro antes de esperar
            // o intervalo já desconta o tempo gasto desenhando
            proximo = (proximo + Duration::from_millis(motor.opcoes.tempo)).max(Instant::now());
            std::thread::sleep(proximo - Instant::now().min(proximo));
            fila.roundtrip(&mut motor)?;
            motor.etapa += 1;
            motor.redesenhar();
        } else if (motor.opcoes.vida > 0 || motor.opcoes.crt) && !motor.grades.is_empty() {
            // pronto, com vida: um quadro a cada 1/fps segundo
            fila.flush()?;
            proximo = (proximo + Duration::from_millis(1000 / motor.opcoes.fps)).max(Instant::now());
            std::thread::sleep(proximo - Instant::now().min(proximo));
            fila.roundtrip(&mut motor)?;
            motor.animar();
            motor.redesenhar();
        } else {
            // pronto: dorme até o sistema pedir algo (sem gastar CPU)
            fila.blocking_dispatch(&mut motor)?;
        }
    }
    Ok(())
}
