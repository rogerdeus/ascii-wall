//! Janela de configurações (Windows): escolher a imagem e ajustar os efeitos.
use crate::config::{self, Config};
use crate::janela::{definir_inicio, inicio_ativo, largo, pedir_reinicio, SOZINHA};
use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use winapi::shared::minwindef::{HINSTANCE, LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::{HBRUSH, HFONT, HMENU, HWND, RECT};
use winapi::um::commctrl::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use winapi::um::commdlg::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use winapi::um::wingdi::{
    CreateFontW, GetDeviceCaps, GetStockObject, SetBkMode, SetTextColor, DEFAULT_CHARSET, FW_BOLD, FW_NORMAL,
    LOGPIXELSX, RGB, TRANSPARENT, WHITE_BRUSH,
};
use winapi::um::winuser::*;

const ID_IMAGEM: i32 = 101;
const ID_PROCURAR: i32 = 102;
// controles deslizantes: o texto com o valor fica no controle de número (id + 100)
const ID_CELULA: i32 = 103;
const ID_VIDA: i32 = 104;
const ID_ONDA: i32 = 105;
const ID_GLITCH: i32 = 106;
const ID_CRT: i32 = 107;
const ID_INVERTER: i32 = 108;
const ID_INICIAR: i32 = 109;
const ID_APLICAR: i32 = 110;
const ID_FECHAR: i32 = 111;
const ID_SUBTITULO: i32 = 120;

// mensagens do controle deslizante (trackbar)
const TBM_GETPOS: UINT = 0x0400;
const TBM_SETPOS: UINT = 0x0405;
const TBM_SETRANGE: UINT = 0x0406;
const TBS_AUTOTICKS: u32 = 0x0001;

thread_local! {
    static ABERTA: Cell<isize> = Cell::new(0);
    static DPI: Cell<i32> = Cell::new(96);
    static FONTE: Cell<isize> = Cell::new(0);
    static FONTE_TITULO: Cell<isize> = Cell::new(0);
}

/// Converte uma medida (pensada para 96 dpi) para o tamanho real da tela.
fn e(v: i32) -> i32 {
    DPI.with(|d| v * d.get() / 96)
}

unsafe fn nova_fonte(pontos: i32, peso: i32) -> HFONT {
    let dpi = DPI.with(|d| d.get());
    CreateFontW(
        -(pontos * dpi / 72), 0, 0, 0, peso, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 0, 0,
        largo("Segoe UI").as_ptr(),
    )
}

#[allow(clippy::too_many_arguments)]
unsafe fn criar(pai: HWND, inst: HINSTANCE, classe: &str, texto: &str, estilo: u32, estendido: u32,
                x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    let c = CreateWindowExW(
        estendido, largo(classe).as_ptr(), largo(texto).as_ptr(), WS_CHILD | WS_VISIBLE | estilo,
        e(x), e(y), e(w), e(h), pai, id as usize as HMENU, inst, null_mut(),
    );
    SendMessageW(c, WM_SETFONT, FONTE.with(|f| f.get()) as WPARAM, 1);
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

fn sufixo(id: i32) -> &'static str {
    match id {
        ID_CELULA => " px",
        ID_VIDA | ID_GLITCH => "%",
        _ => "",
    }
}

unsafe fn valor(h: HWND, id: i32) -> u32 {
    SendMessageW(GetDlgItem(h, id), TBM_GETPOS, 0, 0).max(0) as u32
}

unsafe fn atualizar_numero(h: HWND, id: i32) {
    escrever(h, id + 100, &format!("{}{}", valor(h, id), sufixo(id)));
}

unsafe fn definir_valor(h: HWND, id: i32, v: u32) {
    SendMessageW(GetDlgItem(h, id), TBM_SETPOS, 1, v as isize);
    atualizar_numero(h, id);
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
    let imagem = ler_texto(h, ID_IMAGEM).trim().trim_matches('"').to_string();
    if !std::path::Path::new(&imagem).is_file() {
        aviso(h, "Escolha uma imagem que exista (botão Procurar).");
        return;
    }
    let cfg = Config {
        imagem,
        celula: valor(h, ID_CELULA).clamp(6, 48),
        vida: valor(h, ID_VIDA).min(100),
        crt: marcado(h, ID_CRT),
        onda: valor(h, ID_ONDA).min(100),
        glitch: valor(h, ID_GLITCH).min(100),
        inverter: marcado(h, ID_INVERTER),
    };
    if let Err(erro) = config::gravar(&cfg) {
        aviso(h, &erro);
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
                ID_FECHAR => {
                    DestroyWindow(h);
                }
                _ => {}
            }
            0
        }
        WM_HSCROLL => {
            // um controle deslizante mudou: mostra o valor novo ao lado
            let id = GetDlgCtrlID(lp as HWND);
            if id != 0 {
                atualizar_numero(h, id);
            }
            0
        }
        WM_CTLCOLORSTATIC => {
            // textos sobre fundo branco, sem retângulo cinza
            let dc = wp as winapi::shared::windef::HDC;
            SetBkMode(dc, TRANSPARENT as i32);
            let cor = if GetDlgCtrlID(lp as HWND) == ID_SUBTITULO { RGB(110, 110, 110) } else { RGB(30, 30, 30) };
            SetTextColor(dc, cor);
            GetStockObject(WHITE_BRUSH as i32) as LRESULT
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

/// Uma linha com texto, controle deslizante e o valor ao lado.
unsafe fn linha(h: HWND, inst: HINSTANCE, texto: &str, y: i32, id: i32, min: i32, max: i32) {
    criar(h, inst, "STATIC", texto, 0, 0, 28, y + 6, 175, 20, 0);
    let c = criar(h, inst, "msctls_trackbar32", "", WS_TABSTOP | TBS_AUTOTICKS, 0, 204, y, 250, 30, id);
    SendMessageW(c, TBM_SETRANGE, 1, ((max << 16) | min) as isize);
    criar(h, inst, "STATIC", "", SS_RIGHT, 0, 460, y + 6, 52, 20, id + 100);
}

/// Abre a janela de configurações (ou traz para a frente, se já estiver aberta).
pub unsafe fn abrir(inst: HINSTANCE) {
    let existente = ABERTA.with(|a| a.get()) as HWND;
    if !existente.is_null() {
        SetForegroundWindow(existente);
        return;
    }
    let tela = GetDC(null_mut());
    DPI.with(|d| d.set(GetDeviceCaps(tela, LOGPIXELSX).max(96)));
    ReleaseDC(null_mut(), tela);
    if FONTE.with(|f| f.get()) == 0 {
        FONTE.with(|f| f.set(nova_fonte(9, FW_NORMAL) as isize));
        FONTE_TITULO.with(|f| f.set(nova_fonte(20, FW_BOLD) as isize));
    }
    let ic = INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES };
    InitCommonControlsEx(&ic);

    let nome = largo("AsciiWallConfig");
    let classe = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(procedimento),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: null_mut(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: (COLOR_WINDOW + 1) as usize as HBRUSH,
        lpszMenuName: null(),
        lpszClassName: nome.as_ptr(),
    };
    RegisterClassW(&classe);

    // tamanho pensado para a área útil (sem a barra de título), centralizada na tela
    let estilo = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut r = RECT { left: 0, top: 0, right: e(540), bottom: e(544) };
    AdjustWindowRect(&mut r, estilo, 0);
    let (lw, la) = (r.right - r.left, r.bottom - r.top);
    let x = ((GetSystemMetrics(SM_CXSCREEN) - lw) / 2).max(0);
    let y = ((GetSystemMetrics(SM_CYSCREEN) - la) / 2).max(0);
    let h = CreateWindowExW(
        0, nome.as_ptr(), largo("ASCII Wall").as_ptr(), estilo, x, y, lw, la,
        null_mut(), null_mut(), inst, null_mut(),
    );
    if h.is_null() {
        return;
    }
    ABERTA.with(|a| a.set(h as isize));

    // cabeçalho
    let titulo = criar(h, inst, "STATIC", "ASCII Wall", 0, 0, 24, 12, 400, 36, 0);
    SendMessageW(titulo, WM_SETFONT, FONTE_TITULO.with(|f| f.get()) as WPARAM, 1);
    criar(h, inst, "STATIC", "Papel de parede em arte ASCII animada", 0, 0, 26, 50, 480, 20, ID_SUBTITULO);

    // grupos (criados primeiro, para ficarem por trás dos controles)
    criar(h, inst, "BUTTON", "Imagem", BS_GROUPBOX as u32, 0, 16, 82, 508, 68, 0);
    criar(h, inst, "BUTTON", "Aparência", BS_GROUPBOX as u32, 0, 16, 158, 508, 116, 0);
    criar(h, inst, "BUTTON", "Efeito de TV antiga (CRT)", BS_GROUPBOX as u32, 0, 16, 282, 508, 142, 0);
    criar(h, inst, "BUTTON", "Sistema", BS_GROUPBOX as u32, 0, 16, 432, 508, 56, 0);

    // imagem
    criar(h, inst, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, 28, 108, 340, 26, ID_IMAGEM);
    criar(h, inst, "BUTTON", "Procurar...", WS_TABSTOP | BS_PUSHBUTTON as u32, 0, 378, 107, 134, 28, ID_PROCURAR);

    // aparência
    linha(h, inst, "Tamanho dos caracteres", 180, ID_CELULA, 6, 48);
    linha(h, inst, "Troca de caracteres", 214, ID_VIDA, 0, 100);
    criar(h, inst, "BUTTON", "Inverter (imagem escura em fundo claro)", WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, 28, 246, 420, 22, ID_INVERTER);

    // CRT
    criar(h, inst, "BUTTON", "Ligar o efeito (só em imagens, não em GIF)", WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, 28, 306, 420, 22, ID_CRT);
    linha(h, inst, "Onda", 336, ID_ONDA, 0, 100);
    linha(h, inst, "Chance de glitch", 372, ID_GLITCH, 0, 100);

    // sistema
    criar(h, inst, "BUTTON", "Iniciar com o Windows", WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, 28, 456, 420, 22, ID_INICIAR);

    // botões
    criar(h, inst, "BUTTON", "Salvar e aplicar", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, 262, 498, 148, 32, ID_APLICAR);
    criar(h, inst, "BUTTON", "Fechar", WS_TABSTOP | BS_PUSHBUTTON as u32, 0, 420, 498, 104, 32, ID_FECHAR);

    let c = config::ler().unwrap_or_default();
    escrever(h, ID_IMAGEM, &c.imagem);
    definir_valor(h, ID_CELULA, c.celula);
    definir_valor(h, ID_VIDA, c.vida);
    definir_valor(h, ID_ONDA, c.onda);
    definir_valor(h, ID_GLITCH, c.glitch);
    marcar(h, ID_CRT, c.crt);
    marcar(h, ID_INVERTER, c.inverter);
    marcar(h, ID_INICIAR, inicio_ativo());
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
}
