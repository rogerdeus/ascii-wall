//! ASCII Wall para Windows: papel de parede em arte ASCII colorida, atrás dos ícones.
#[path = "../../motor/src/arte.rs"]
mod arte;
#[path = "../../motor/src/efeitos.rs"]
mod efeitos;
mod config;
#[cfg(windows)]
mod configuracao;
mod nucleo;
#[allow(dead_code)]
mod render;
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

/// Tira `--nome valor` da lista de argumentos e devolve o valor.
fn retirar(args: &mut Vec<String>, nome: &str) -> Option<String> {
    let i = args.iter().position(|a| a == nome)?;
    let fim = (i + 2).min(args.len());
    args.drain(i..fim).nth(1)
}

fn executar() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let tem_png = args.iter().any(|a| a == "--png");
    let png = retirar(&mut args, "--png");
    if tem_png && png.is_none() {
        return Err("--png precisa de um nome de arquivo".into());
    }
    // jeito de se encaixar no fundo do Windows: progman (padrão), filho, irmao ou topo
    let modo = retirar(&mut args, "--modo").unwrap_or_else(|| "progman".into());
    let gdi = args.iter().any(|a| a == "--gdi");
    args.retain(|a| a != "--gdi");
    let depurar = args.iter().any(|a| a == "--debug");
    args.retain(|a| a != "--debug");
    let silencioso = args.iter().any(|a| a == "--silencioso");
    args.retain(|a| a != "--silencioso");
    let mut abrir_config = false;
    let solido = args.iter().any(|a| a == "--solido");
    args.retain(|a| a != "--solido");
    if args.is_empty() {
        // sem argumentos: usa a configuração salva, ou abre a janela de configurações
        match config::ler() {
            Some(c) => {
                args = c.para_args();
                abrir_config = !silencioso; // aberto à mão: mostra também a janela de configurações
            }
            None => {
                #[cfg(windows)]
                return janela::configurar_sozinho();
            }
        }
    }
    let (caminho, opcoes) = arte::Opcoes::ler(args.into_iter())?;
    let cena = Cena::nova(carregar(&caminho)?, opcoes);

    if let Some(saida) = png {
        return salvar_png(cena, &saida);
    }
    #[cfg(windows)]
    {
        janela::executar(cena, &modo, solido, gdi, depurar, abrir_config)
    }
    #[cfg(not(windows))]
    {
        let _ = (cena, modo, solido, gdi, depurar, abrir_config);
        Err("este programa é para Windows. Para testar em outro sistema, use --png saida.png".into())
    }
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        config::registrar_erro(&format!("pane: {info}"));
        config::anotar(&format!("pane: {info}"));
    }));
    config::anotar("iniciou");
    if let Err(e) = executar() {
        eprintln!("Erro: {e}");
        config::registrar_erro(&e);
        config::anotar(&format!("terminou com erro: {e}"));
        std::process::exit(1);
    }
}
