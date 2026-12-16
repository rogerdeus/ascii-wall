//! Desenha a grade em pixels, na resolução de cada etapa da revelação.
use crate::arte::Grade;
use font8x8::{UnicodeFonts, BASIC_FONTS};

const CARACTERES: &str = " .'`^\",:;-_~!i|l1()[]{}?+<>=*/\\trjfxnuvczXYUJCLQ0OZmwqpdbkhaoIT23456789$&8%B@#MWNR";

const PASSOS: u32 = 48; // mais passos = transição mais suave
const INICIO: f32 = 12.0; // no começo o caractere é 12x maior que o final

/// Tamanhos de caractere (em pixels) de cada passo, do maior ao final.
pub fn tamanhos(celula: u32) -> Vec<u32> {
    let mut lista: Vec<u32> = (0..=PASSOS)
        .map(|i| {
            // redução proporcional: cada passo encolhe a mesma porcentagem
            let escala = INICIO.powf(1.0 - i as f32 / PASSOS as f32);
            (celula as f32 * escala).round() as u32
        })
        .collect();
    lista.dedup(); // passos com o mesmo tamanho seriam uma pausa
    lista
}

fn rampa() -> Vec<char> {
    let mut lista: Vec<char> = CARACTERES.chars().collect();
    lista.sort_by_key(|&c| {
        BASIC_FONTS.get(c).map_or(0, |g| g.iter().map(|b| b.count_ones()).sum::<u32>())
    });
    lista
}

/// Desenha a grade ocupando sempre a mesma área (area_l x area_a), no centro da tela.
/// Assim a imagem não muda de tamanho enquanto os caracteres diminuem.
pub fn desenhar(grade: &Grade, (area_l, area_a): (u32, u32), vida: &[i8], buf: &mut [u8], largura: u32, altura: u32) {
    for p in buf.chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 0, 255]);
    }
    let rampa = rampa();
    let x0 = largura.saturating_sub(area_l) / 2;
    let y0 = altura.saturating_sub(area_a) / 2;

    for lin in 0..grade.linhas {
        let (topo, base) = (lin * area_a / grade.linhas, (lin + 1) * area_a / grade.linhas);
        for col in 0..grade.colunas {
            let (esq, dir) = (col * area_l / grade.colunas, (col + 1) * area_l / grade.colunas);
            let celula = &grade.celulas[(lin * grade.colunas + col) as usize];
            // vida: o caractere varia alguns tons, mas o fundo escuro fica limpo
            let mut nivel = (celula.brilho as usize * rampa.len() / 256) as i32;
            if celula.brilho > 12 {
                nivel += vida.get((lin * grade.colunas + col) as usize).copied().unwrap_or(0) as i32;
            }
            let c = rampa[nivel.clamp(0, rampa.len() as i32 - 1) as usize];
            let Some(glifo) = BASIC_FONTS.get(c) else { continue };
            let [r, g, b] = celula.cor;
            for y in topo..base {
                let bits = glifo[((y - topo) * 8 / (base - topo)) as usize];
                for x in esq..dir {
                    if bits & (1 << ((x - esq) * 8 / (dir - esq))) == 0 {
                        continue;
                    }
                    let (px, py) = (x0 + x, y0 + y);
                    if px < largura && py < altura {
                        let i = ((py * largura + px) * 4) as usize;
                        buf[i..i + 4].copy_from_slice(&[b, g, r, 255]);
                    }
                }
            }
        }
    }
}

/// Efeito de TV de tubo: onda que desce pela tela, glitch e linhas de varredura.
/// `origem` é a imagem pronta; o resultado vai para `destino`.
pub fn crt(origem: &[u8], destino: &mut [u8], largura: u32, altura: u32, t: f32, onda: f32, glitch: Option<(u32, u32)>) {
    let (w, h) = (largura as usize, altura as usize);
    let banda = (t * 250.0) % (altura as f32 + 400.0) - 200.0; // posição da onda
    for y in 0..h {
        let d = y as f32 - banda;
        let mut desvio = (onda * (-d * d / 7200.0).exp() * (y as f32 * 0.08 + t * 14.0).sin()) as i32;
        if let Some((gy, gh)) = glitch {
            if y as u32 >= gy && (y as u32) < gy + gh {
                desvio += if (y / 6) % 2 == 0 { 40 } else { -24 };
            }
        }
        let (de, para) = (&origem[y * w * 4..(y + 1) * w * 4], &mut destino[y * w * 4..(y + 1) * w * 4]);
        let d = desvio.unsigned_abs().min(largura) as usize * 4;
        if desvio == 0 {
            para.copy_from_slice(de);
        } else if desvio > 0 {
            para[..d].fill(0);
            para[d..].copy_from_slice(&de[..w * 4 - d]);
        } else {
            para[..w * 4 - d].copy_from_slice(&de[d..]);
            para[w * 4 - d..].fill(0);
        }
        if y % 3 == 2 {
            // linha de varredura: escurece a cada 3 linhas
            for px in para.chunks_exact_mut(4) {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 179) >> 8) as u8;
                }
            }
        }
    }
}
