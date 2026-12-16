//! Transforma a imagem numa grade de brilhos e cores.
use image::{imageops::FilterType, RgbaImage};

const USO: &str = "uso: ascii-motor IMAGEM [--celula 8] [--tempo 45] [--inverter] [--vida 4] [--fps 20] [--sem-crt] [--onda 10] [--glitch 3]";

pub struct Opcoes {
    pub celula: u32, // largura e altura de cada caractere, em pixels
    pub tempo: u64,  // milissegundos por etapa da revelação
    pub inverter: bool,
    pub vida: u64, // % de caracteres que trocam a cada quadro (0 desliga)
    pub fps: u64,
    pub crt: bool,
    pub onda: u32,   // deslocamento máximo da onda, em pixels
    pub glitch: u64, // % de chance de glitch por quadro
}

impl Opcoes {
    pub fn ler(mut args: impl Iterator<Item = String>) -> Result<(String, Self), String> {
        let mut caminho = None;
        let mut o = Opcoes { celula: 8, tempo: 45, inverter: false, vida: 4, fps: 20, crt: true, onda: 10, glitch: 3 };
        while let Some(a) = args.next() {
            let mut numero = || args.next().and_then(|v| v.parse::<u32>().ok()).ok_or(USO);
            match a.as_str() {
                "--celula" => o.celula = numero()?.clamp(6, 48),
                "--tempo" => o.tempo = numero()? as u64,
                "--inverter" => o.inverter = true,
                "--sem-crt" => o.crt = false,
                "--onda" => o.onda = numero()?.min(100),
                "--glitch" => o.glitch = (numero()? as u64).min(100),
                "--vida" => o.vida = (numero()? as u64).min(100),
                "--fps" => o.fps = (numero()? as u64).clamp(1, 60),
                _ if caminho.is_none() && !a.starts_with("--") => caminho = Some(a),
                _ => return Err(USO.into()),
            }
        }
        Ok((caminho.ok_or(USO)?, o))
    }
}

pub struct Celula {
    pub brilho: u8,
    pub cor: [u8; 3],
}

pub struct Grade {
    pub colunas: u32,
    pub linhas: u32,
    pub celulas: Vec<Celula>,
}

impl Grade {
    pub fn nova(img: &RgbaImage, largura: u32, altura: u32, celula: u32, o: &Opcoes) -> Grade {
        let (max_col, max_lin) = ((largura / celula).max(1), (altura / celula).max(1));
        let escala = (max_col as f32 / img.width() as f32).min(max_lin as f32 / img.height() as f32);
        let colunas = ((img.width() as f32 * escala) as u32).clamp(1, max_col);
        let linhas = ((img.height() as f32 * escala) as u32).clamp(1, max_lin);
        let menor = image::imageops::resize(img, colunas, linhas, FilterType::Triangle);

        let mut celulas: Vec<Celula> = menor
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0;
                // a transparência se mistura com o fundo (branco se for inverter)
                let fundo = if o.inverter { 255 } else { 0 };
                let cor = [r, g, b]
                    .map(|v| ((v as u32 * a as u32 + fundo * (255 - a as u32)) / 255) as u8);
                let maior = cor[0].max(cor[1]).max(cor[2]);
                let brilho = if o.inverter { 255 - cor[0].min(cor[1]).min(cor[2]) } else { maior };
                // clareia as cores, para a tela não ficar escura
                let cor = cor.map(|v| ((v as f32 / 255.0).powf(0.75) * 255.0) as u8);
                Celula { brilho, cor }
            })
            .collect();

        // contraste automático: estica a faixa entre 1% e 99% dos brilhos
        let mut ordem: Vec<u8> = celulas.iter().map(|c| c.brilho).collect();
        ordem.sort_unstable();
        let (min, max) = (ordem[ordem.len() / 100], ordem[ordem.len() * 99 / 100]);
        if max > min {
            for c in &mut celulas {
                let v = (c.brilho.saturating_sub(min)) as u32 * 255 / (max - min) as u32;
                c.brilho = v.min(255) as u8;
            }
        }
        Grade { colunas, linhas, celulas }
    }
}
