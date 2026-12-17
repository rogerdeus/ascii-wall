//! ASCII Wall para Windows: papel de parede em arte ASCII colorida, atrás dos ícones.
#[path = "../../motor/src/arte.rs"]
mod arte;
#[path = "../../motor/src/efeitos.rs"]
mod efeitos;
mod nucleo;
#[cfg(windows)]
mod janela;

use image::RgbaImage;
use nucleo::Cena;

fn carregar(caminho: &str) -> Result<RgbaImage, String> {
    let mut imagem = image::open(caminho)
        .map_err(|e| format!("não consegui abrir \"{caminho}\": {e}"))?
        .to_rgba8();
    // imagens enormes são reduzidas uma vez, para preparar os passos mais rápido
    if imagem.width() > 1280 || imagem.height() > 1280 {
        imagem = image::DynamicImage::ImageRgba8(imagem).thumbnail(1280, 1280).to_rgba8();
    }
    Ok(imagem)
}

/// Modo de teste (qualquer sistema): grava o quadro final num PNG, sem abrir janela.
fn salvar_png(mut cena: Cena, saida: &str) -> Result<(), String> {
    let (w, h) = (1280u32, 720u32);
    cena.preparar(w, h);
    while cena.revelando() {
        cena.avancar();
    }
    for _ in 0..40 {
        cena.animar();
    }
    let mut buf = vec![0u8; (w * h * 4) as usize];
    cena.desenhar(&mut buf);
    let rgb: Vec<u8> = buf.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    image::RgbImage::from_raw(w, h, rgb)
        .ok_or("tamanho inesperado")?
        .save(saida)
        .map_err(|e| e.to_string())
}

fn executar() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let png = args.iter().position(|a| a == "--png").map(|i| {
        let fim = (i + 2).min(args.len());
        args.drain(i..fim).nth(1)
    });
    let (caminho, opcoes) = arte::Opcoes::ler(args.into_iter())?;
    let cena = Cena::nova(carregar(&caminho)?, opcoes);

    if let Some(saida) = png {
        return salvar_png(cena, &saida.ok_or("--png precisa de um nome de arquivo")?);
    }
    #[cfg(windows)]
    {
        janela::executar(cena)
    }
    #[cfg(not(windows))]
    {
        let _ = cena;
        Err("este programa é para Windows. Para testar em outro sistema, use --png saida.png".into())
    }
}

fn main() {
    if let Err(e) = executar() {
        eprintln!("Erro: {e}");
        std::process::exit(1);
    }
}
