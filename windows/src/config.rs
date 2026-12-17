//! Configuração salva em arquivo, para o programa rodar sem argumentos no terminal.
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub imagem: String,
    pub celula: u32,
    pub vida: u32,
    pub crt: bool,
    pub onda: u32,
    pub glitch: u32,
    pub inverter: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { imagem: String::new(), celula: 8, vida: 4, crt: true, onda: 10, glitch: 3, inverter: false }
    }
}

pub fn caminho() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("AsciiWall").join("config.txt"))
}

/// Anota um erro em erro.txt (ao lado da configuração), para ver o que houve quando não há console.
pub fn registrar_erro(texto: &str) {
    if let Some(p) = caminho().and_then(|p| p.parent().map(|d| d.join("erro.txt"))) {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let _ = std::fs::write(p, format!("{texto}\n"));
    }
}

/// Acrescenta uma linha em log.txt (ao lado da configuração): ajuda a achar falhas sem console.
pub fn anotar(texto: &str) {
    use std::io::Write;
    if let Some(p) = caminho().and_then(|p| p.parent().map(|d| d.join("log.txt"))) {
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = writeln!(f, "[pid {}] {texto}", std::process::id());
        }
    }
}

/// Lê a configuração salva. `None` se não existe ou não tem imagem.
pub fn ler() -> Option<Config> {
    let texto = std::fs::read_to_string(caminho()?).ok()?;
    let mut c = Config::default();
    for linha in texto.lines() {
        let Some((k, v)) = linha.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let n = || v.parse::<u32>().ok();
        match k {
            "imagem" => c.imagem = v.to_string(),
            "celula" => c.celula = n().unwrap_or(c.celula),
            "vida" => c.vida = n().unwrap_or(c.vida),
            "onda" => c.onda = n().unwrap_or(c.onda),
            "glitch" => c.glitch = n().unwrap_or(c.glitch),
            "crt" => c.crt = v == "1",
            "inverter" => c.inverter = v == "1",
            _ => {}
        }
    }
    if c.imagem.is_empty() { None } else { Some(c) }
}

pub fn gravar(c: &Config) -> Result<(), String> {
    let p = caminho().ok_or("não achei a pasta de configuração")?;
    if let Some(pasta) = p.parent() {
        std::fs::create_dir_all(pasta).map_err(|e| format!("não consegui criar a pasta: {e}"))?;
    }
    let texto = format!(
        "imagem={}\ncelula={}\nvida={}\nonda={}\nglitch={}\ncrt={}\ninverter={}\n",
        c.imagem, c.celula, c.vida, c.onda, c.glitch, c.crt as u8, c.inverter as u8
    );
    std::fs::write(&p, texto).map_err(|e| format!("não consegui salvar a configuração: {e}"))
}

impl Config {
    /// Os mesmos argumentos que se digitaria no terminal.
    pub fn para_args(&self) -> Vec<String> {
        let mut a = vec![
            self.imagem.clone(),
            "--celula".into(), self.celula.to_string(),
            "--vida".into(), self.vida.to_string(),
            "--onda".into(), self.onda.to_string(),
            "--glitch".into(), self.glitch.to_string(),
        ];
        if !self.crt {
            a.push("--sem-crt".into());
        }
        if self.inverter {
            a.push("--inverter".into());
        }
        a
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta() {
        let pasta = std::env::temp_dir().join("aw-teste-config");
        std::env::set_var("APPDATA", &pasta);
        let c = Config { imagem: "C:\\a b\\x.png".into(), celula: 12, vida: 0, crt: false, onda: 5, glitch: 9, inverter: true };
        gravar(&c).unwrap();
        assert_eq!(ler(), Some(c.clone()));
        assert!(c.para_args().contains(&"--sem-crt".to_string()));
    }
}
