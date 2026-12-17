//! Janela de configurações (Windows): escolher a imagem e ajustar os efeitos.
use crate::config::{self, Config};
use crate::janela::{definir_inicio, inicio_ativo, largo, pedir_reinicio, SOZINHA};
use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use winapi::shared::minwindef::{HINSTANCE, LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::{HBRUSH, HMENU, HWND};
use winapi::um::commdlg::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use winapi::um::wingdi::{GetStockObject, DEFAULT_GUI_FONT};
use winapi::um::winuser::*;

const ID_IMAGEM: i32 = 101;
const ID_PROCURAR: i32 = 102;
const ID_CELULA: i32 = 103;
const ID_VIDA: i32 = 104;
const ID_ONDA: i32 = 105;
const ID_GLITCH: i32 = 106;
const ID_CRT: i32 = 107;
const ID_INVERTER: i32 = 108;
const ID_INICIAR: i32 = 109;
const ID_APLICAR: i32 = 110;
const ID_CANCELAR: i32 = 111;

thread_local! {
    static ABERTA: Cell<isize> = Cell::new(0);
}

unsafe fn criar(pai: HWND, inst: HINSTANCE, classe: &str, texto: &str, estilo: u32, estendido: u32,
                x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    let c = CreateWindowExW(
        estendido, largo(classe).as_ptr(), largo(texto).as_ptr(), WS_CHILD | WS_VISIBLE | estilo,
        x, y, w, h, pai, id as usize as HMENU, inst, null_mut(),
    );
    SendMessageW(c, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT as i32) as WPARAM, 1);
    c
}

unsafe fn ler_texto(h: HWND, id: i32) -> String {
    let mut b = [0u16; 1040];
    let n = GetWindowTextW(GetDlgItem(h, id), b.as_mut_ptr(), 1040);
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

unsafe fn escrever(h: HWND, id: i32, s: &str) {
    SetWindowTextW(GetDlgItem(h, id), largo(s).as_ptr());
}

unsafe fn marcado(h: HWND, id: i32) -> bool {
    SendMessageW(GetDlgItem(h, id), BM_GETCHECK, 0, 0) == 1
}

unsafe fn marcar(h: HWND, id: i32, v: bool) {
    SendMessageW(GetDlgItem(h, id), BM_SETCHECK, v as usize, 0);
}

unsafe fn aviso(h: HWND, texto: &str) {
    MessageBoxW(h, largo(texto).as_ptr(), largo("ASCII Wall").as_ptr(), MB_OK | MB_ICONWARNING);
}

unsafe fn procurar(h: HWND) {
    let mut arq = [0u16; 1024];
    let filtro: Vec<u16> = "Imagens\0*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp\0Todos os arquivos\0*.*\0\0"
        .encode_utf16()
        .collect();
    let mut o: OPENFILENAMEW = zeroed();
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = h;
    o.lpstrFilter = filtro.as_ptr();
    o.lpstrFile = arq.as_mut_ptr();
    o.nMaxFile = 1024;
    o.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;
    if GetOpenFileNameW(&mut o) != 0 {
        let n = arq.iter().position(|&c| c == 0).unwrap_or(0);
        escrever(h, ID_IMAGEM, &String::from_utf16_lossy(&arq[..n]));
    }
}

unsafe fn aplicar(h: HWND) {
    let num = |id: i32, min: u32, max: u32, padrao: u32| {
        ler_texto(h, id).trim().parse::<u32>().unwrap_or(padrao).clamp(min, max)
    };
    let imagem = ler_texto(h, ID_IMAGEM).trim().trim_matches('"').to_string();
    if !std::path::Path::new(&imagem).is_file() {
        aviso(h, "Escolha uma imagem que exista (botão Procurar).");
        return;
    }
    let cfg = Config {
        imagem,
        celula: num(ID_CELULA, 6, 48, 8),
        vida: num(ID_VIDA, 0, 100, 4),
        crt: marcado(h, ID_CRT),
        onda: num(ID_ONDA, 0, 100, 10),
        glitch: num(ID_GLITCH, 0, 100, 3),
        inverter: marcado(h, ID_INVERTER),
    };
    if let Err(e) = config::gravar(&cfg) {
        aviso(h, &e);
        return;
    }
    crate::config::anotar("configuração salva");
    definir_inicio(marcado(h, ID_INICIAR));
    pedir_reinicio(h);
}

unsafe extern "system" fn procedimento(h: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            match (wp & 0xFFFF) as i32 {
                ID_PROCURAR => procurar(h),
                ID_APLICAR => aplicar(h),
                ID_CANCELAR => {
                    DestroyWindow(h);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(h);
            0
        }
        WM_DESTROY => {
            ABERTA.with(|a| a.set(0));
            if SOZINHA.load(Ordering::Relaxed) {
                PostQuitMessage(0);
            }
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// Abre a janela de configurações (ou traz para a frente, se já estiver aberta).
pub unsafe fn abrir(inst: HINSTANCE) {
    let existente = ABERTA.with(|a| a.get()) as HWND;
    if !existente.is_null() {
        SetForegroundWindow(existente);
        return;
    }
    let nome = largo("AsciiWallConfig");
    let classe = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(procedimento),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: null_mut(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: (COLOR_BTNFACE + 1) as usize as HBRUSH,
        lpszMenuName: null(),
        lpszClassName: nome.as_ptr(),
    };
    RegisterClassW(&classe);
    let h = CreateWindowExW(
        0, nome.as_ptr(), largo("ASCII Wall - Configurações").as_ptr(),
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
        CW_USEDEFAULT, CW_USEDEFAULT, 520, 420, null_mut(), null_mut(), inst, null_mut(),
    );
    if h.is_null() {
        return;
    }
    ABERTA.with(|a| a.set(h as isize));
    let borda = WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL;

    criar(h, inst, "STATIC", "Imagem:", 0, 0, 16, 18, 60, 20, 0);
    criar(h, inst, "EDIT", "", borda, 0, 80, 14, 320, 24, ID_IMAGEM);
    criar(h, inst, "BUTTON", "Procurar...", WS_TABSTOP | BS_PUSHBUTTON, 0, 410, 13, 84, 26, ID_PROCURAR);

    let linhas: [(&str, i32, i32); 4] = [
        ("Tamanho dos caracteres (6 a 48):", 56, ID_CELULA),
        ("Troca de caracteres, % (0 desliga):", 92, ID_VIDA),
        ("Onda do CRT (0 a 100):", 128, ID_ONDA),
        ("Glitch, % de chance (0 a 100):", 164, ID_GLITCH),
    ];
    for (rotulo, y, id) in linhas {
        criar(h, inst, "STATIC", rotulo, 0, 0, 16, y + 4, 230, 20, 0);
        criar(h, inst, "EDIT", "", borda | ES_NUMBER, 0, 250, y, 60, 24, id);
    }
    criar(h, inst, "BUTTON", "Efeito CRT (só em imagens)", WS_TABSTOP | BS_AUTOCHECKBOX, 0, 16, 204, 400, 22, ID_CRT);
    criar(h, inst, "BUTTON", "Inverter (imagem escura em fundo claro)", WS_TABSTOP | BS_AUTOCHECKBOX, 0, 16, 232, 400, 22, ID_INVERTER);
    criar(h, inst, "BUTTON", "Iniciar com o Windows", WS_TABSTOP | BS_AUTOCHECKBOX, 0, 16, 260, 400, 22, ID_INICIAR);
    criar(h, inst, "BUTTON", "Aplicar e reiniciar", WS_TABSTOP | BS_DEFPUSHBUTTON, 0, 250, 300, 140, 30, ID_APLICAR);
    criar(h, inst, "BUTTON", "Cancelar", WS_TABSTOP | BS_PUSHBUTTON, 0, 400, 300, 94, 30, ID_CANCELAR);

    let c = config::ler().unwrap_or_default();
    escrever(h, ID_IMAGEM, &c.imagem);
    escrever(h, ID_CELULA, &c.celula.to_string());
    escrever(h, ID_VIDA, &c.vida.to_string());
    escrever(h, ID_ONDA, &c.onda.to_string());
    escrever(h, ID_GLITCH, &c.glitch.to_string());
    marcar(h, ID_CRT, c.crt);
    marcar(h, ID_INVERTER, c.inverter);
    marcar(h, ID_INICIAR, inicio_ativo());
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
}
