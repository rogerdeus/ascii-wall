// No Windows, embute um "manifesto" no .exe para a janela de configurações usar o visual moderno
// (controles do Windows 10/11, em vez do estilo antigo).
fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("AsciiWall"))
            .expect("não consegui embutir o manifesto");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
