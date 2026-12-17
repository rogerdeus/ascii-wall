//! Parte do Windows: cria uma janela atrás dos ícones da área de trabalho e a desenha.
use crate::nucleo::Cena;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use winapi::shared::minwindef::{BOOL, FALSE, LPARAM, LRESULT, TRUE, UINT, WPARAM};
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HWND, POINT, RECT};
use winapi::um::errhandlingapi::GetLastError;
use winapi::um::libloaderapi::GetModuleHandleW;
use winapi::um::shellapi::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW};
use winapi::um::wincon::FreeConsole;
use winapi::um::processthreadsapi::GetCurrentProcess;
use winapi::um::psapi::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use winapi::um::winnt::{KEY_READ, KEY_WRITE, REG_SZ};
use winapi::um::winreg::{RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY_CURRENT_USER};
use winapi::shared::minwindef::HKEY;
use winapi::um::wingdi::{StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY};
use winapi::um::winuser::*;

#[link(name = "shell32")]
extern "system" {
    fn SHQueryUserNotificationState(estado: *mut i32) -> i32;
}

static DEPURAR: AtomicBool = AtomicBool::new(false);
pub(crate) static SOZINHA: AtomicBool = AtomicBool::new(false);
static REINICIAR: AtomicBool = AtomicBool::new(false);
static QUADROS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Anota no log quanta RAM o programa usa agora (WS = na memória, PRIV = reservada).
fn memoria(momento: &str) {
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            c.cb,
        );
        if ok != 0 {
            crate::config::anotar(&format!(
                "memória ({momento}): WS={} MB, PRIV={} MB",
                c.WorkingSetSize / 1_048_576,
                c.PrivateUsage / 1_048_576
            ));
        }
    }
}

macro_rules! dep {
    ($($t:tt)*) => { if DEPURAR.load(Ordering::Relaxed) { eprintln!($($t)*); } };
}

const MSG_BANDEJA: UINT = WM_APP + 1;
const ID_SAIR: usize = 1;
const ID_INICIAR: usize = 2;
const ID_CONFIG: usize = 3;
const CHAVE_INICIO: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const NOME_INICIO: &str = "AsciiWall";

thread_local! {
    static JANELA: Cell<isize> = Cell::new(0);
    static BANDEJA: Cell<isize> = Cell::new(0);
}

/// Fecha o programa e o abre de novo (ao aplicar as configurações, ele lê o arquivo salvo).
pub(crate) unsafe fn pedir_reinicio(config: HWND) {
    crate::config::anotar("pedido de reinício");
    REINICIAR.store(true, Ordering::Relaxed);
    let b = BANDEJA.with(|b| b.get()) as HWND;
    DestroyWindow(if b.is_null() { config } else { b });
}

fn reiniciar() {
    use std::os::windows::process::CommandExt;
    if REINICIAR.load(Ordering::Relaxed) {
        if let Ok(exe) = std::env::current_exe() {
            // 0x08000000 = sem janela de console
            use std::process::Stdio;
            crate::config::anotar("reiniciando");
            let r = std::process::Command::new(exe)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x0800_0000)
                .spawn();
            if let Err(e) = r {
                crate::config::registrar_erro(&format!("não consegui reabrir o programa: {e}"));
            }
        }
    }
}

/// Primeira execução, sem imagem escolhida: só a janela de configurações.
pub fn configurar_sozinho() -> Result<(), String> {
    SOZINHA.store(true, Ordering::Relaxed);
    unsafe {
        FreeConsole();
        SetProcessDPIAware();
        crate::configuracao::abrir(GetModuleHandleW(null()));
        crate::config::anotar("entrando no laço de mensagens");
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    crate::config::anotar("saiu do laço de mensagens");
    reiniciar();
    Ok(())
}

struct Estado {
    cena: Cena,
    buf: Vec<u8>,
    w: u32,
    h: u32,
    gpu: Option<crate::render::Gpu>,
}

thread_local! {
    static APP: RefCell<Option<Estado>> = RefCell::new(None);
}

pub(crate) fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Há um programa em tela cheia (jogo, vídeo, apresentação) por cima?
fn tela_cheia() -> bool {
    let mut e: i32 = 0;
    let r = unsafe { SHQueryUserNotificationState(&mut e) };
    // 2 = ocupado/tela cheia, 3 = tela cheia Direct3D, 4 = apresentação
    r >= 0 && matches!(e, 2 | 3 | 4)
}

extern "system" fn procurar(janela: HWND, destino: LPARAM) -> BOOL {
    unsafe {
        let def = FindWindowExW(janela, null_mut(), largo("SHELLDLL_DefView").as_ptr(), null());
        if !def.is_null() {
            // o WorkerW logo depois desta janela fica atrás dos ícones
            let atras = FindWindowExW(null_mut(), janela, largo("WorkerW").as_ptr(), null());
            *(destino as *mut HWND) = atras;
        }
    }
    TRUE
}

unsafe fn classe(h: HWND) -> String {
    let mut nome = [0u16; 64];
    let n = GetClassNameW(h, nome.as_mut_ptr(), 64);
    String::from_utf16_lossy(&nome[..n.max(0) as usize])
}

/// Texto de diagnóstico sobre uma janela.
unsafe fn descrever(h: HWND) -> String {
    if h.is_null() {
        return "(nenhuma)".into();
    }
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    format!(
        "{:?} classe={} visivel={} posicao=({},{}) tamanho={}x{}",
        h, classe(h), IsWindowVisible(h) != 0, r.left, r.top, r.right - r.left, r.bottom - r.top
    )
}

extern "system" fn listar_filhos(h: HWND, destino: LPARAM) -> BOOL {
    unsafe {
        let lista = &mut *(destino as *mut Vec<String>);
        lista.push(descrever(h));
    }
    TRUE
}

extern "system" fn listar_workerw(h: HWND, destino: LPARAM) -> BOOL {
    unsafe {
        if classe(h) == "WorkerW" {
            let lista = &mut *(destino as *mut Vec<String>);
            lista.push(descrever(h));
        }
    }
    TRUE
}

/// Acha onde pendurar a janela. Devolve o pai e, se preciso, a janela que ficará acima dela.
unsafe fn achar_fundo(modo: &str) -> Result<(HWND, Option<HWND>), String> {
    let progman = FindWindowW(largo("Progman").as_ptr(), null());
    if progman.is_null() {
        return Err("não encontrei a área de trabalho (Progman)".into());
    }
    // pede ao Explorer para criar o WorkerW
    let mut r: usize = 0;
    SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_NORMAL, 1000, &mut r);

    let depurar = DEPURAR.load(Ordering::Relaxed);
    let mut filhos: Vec<String> = Vec::new();
    if depurar {
        eprintln!("Progman: {}", descrever(progman));
        EnumChildWindows(progman, Some(listar_filhos), &mut filhos as *mut Vec<String> as LPARAM);
        eprintln!("Janelas dentro do Progman (de cima para baixo):");
        for f in &filhos {
            eprintln!("  {f}");
        }
        let mut topo: Vec<String> = Vec::new();
        EnumWindows(Some(listar_workerw), &mut topo as *mut Vec<String> as LPARAM);
        eprintln!("WorkerW de nível superior:");
        for t in &topo {
            eprintln!("  {t}");
        }
    }

    let dentro = FindWindowExW(progman, null_mut(), largo("WorkerW").as_ptr(), null());
    let defview = FindWindowExW(progman, null_mut(), largo("SHELLDLL_DefView").as_ptr(), null());
    let mut irmao: HWND = null_mut();
    EnumWindows(Some(procurar), &mut irmao as *mut HWND as LPARAM);

    match modo {
        "filho" if !dentro.is_null() => Ok((dentro, None)),
        "irmao" if !irmao.is_null() => Ok((irmao, None)),
        "topo" => Ok((progman, Some(HWND_TOP))),
        "progman" => Ok((progman, Some(if defview.is_null() { HWND_BOTTOM } else { defview }))),
        "auto" => Ok((progman, Some(if defview.is_null() { HWND_BOTTOM } else { defview }))),
        _ => Err(format!("o modo \"{modo}\" não é possível neste Windows (veja a lista acima)")),
    }
}

unsafe fn blit(hdc: HDC, e: &Estado) {
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = e.w as i32;
    bmi.bmiHeader.biHeight = -(e.h as i32); // de cima para baixo
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    StretchDIBits(
        hdc, 0, 0, e.w as i32, e.h as i32, 0, 0, e.w as i32, e.h as i32,
        e.buf.as_ptr() as *const c_void, &bmi, DIB_RGB_COLORS, SRCCOPY,
    );
}

/// Desenha direto na janela, sem esperar o Windows pedir (WM_PAINT).
unsafe fn desenhar_agora(janela: HWND) {
    let hdc = GetDC(janela);
    if !hdc.is_null() {
        APP.with(|a| {
            if let Some(e) = a.borrow().as_ref() {
                blit(hdc, e);
            }
        });
        ReleaseDC(janela, hdc);
    }
}

unsafe fn pintar(janela: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(janela, &mut ps);
    APP.with(|a| {
        if let Some(e) = a.borrow().as_ref() {
            if e.gpu.is_none() {
                blit(hdc, e);
            }
        }
    });
    EndPaint(janela, &ps);
}

unsafe fn quadro(janela: HWND) {
    // não gasta nada enquanto há algo em tela cheia por cima
    if tela_cheia() {
        return;
    }
    let mut gpu_ok = false;
    APP.with(|a| {
        let mut a = a.borrow_mut();
        let Some(e) = a.as_mut() else { return };
        if e.cena.revelando() {
            e.cena.avancar();
            if !e.cena.revelando() {
                // revelação pronta: passa para o ritmo da animação, ou para de vez
                KillTimer(janela, 1);
                memoria("revelação pronta");
                if e.cena.animado() {
                    SetTimer(janela, 1, 1000 / e.cena.opcoes.fps as UINT, None);
                }
            }
        } else {
            e.cena.animar();
            if QUADROS.fetch_add(1, Ordering::Relaxed) == 200 {
                memoria("200 quadros depois");
            }
        }
        e.cena.desenhar(&mut e.buf);
        if let Some(g) = &e.gpu {
            g.mostrar(&e.buf);
            gpu_ok = true;
        } else {
            InvalidateRect(janela, null(), FALSE);
        }
    });
    if !gpu_ok {
        desenhar_agora(janela);
    }
}

unsafe extern "system" fn procedimento(janela: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            pintar(janela);
            0
        }
        WM_TIMER => {
            quadro(janela);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(janela, msg, wp, lp),
    }
}

/// Comando que o Windows vai rodar ao entrar: este programa, com os mesmos argumentos
/// (caminhos de arquivo viram caminhos completos, pois ao iniciar a pasta atual é outra).
fn comando_inicio() -> String {
    let exe = std::env::current_exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    let mut c = format!("\"{}\"", exe);
    if crate::config::ler().is_some() {
        // o programa lê a imagem e as opções do arquivo; "--silencioso" não abre a janela de configurações
        c.push_str(" --silencioso");
        return c;
    }
    for a in std::env::args().skip(1) {
        if a == "--debug" {
            continue;
        }
        let mut arg = a.clone();
        if std::path::Path::new(&a).is_file() {
            if let Ok(completo) = std::fs::canonicalize(&a) {
                arg = completo.to_string_lossy().trim_start_matches("\\\\?\\").to_string();
            }
        }
        c.push_str(&format!(" \"{}\"", arg));
    }
    c
}

unsafe fn abrir_chave(acesso: u32) -> Option<HKEY> {
    let mut chave: HKEY = null_mut();
    let r = RegOpenKeyExW(HKEY_CURRENT_USER, largo(CHAVE_INICIO).as_ptr(), 0, acesso, &mut chave);
    if r == 0 { Some(chave) } else { None }
}

pub(crate) unsafe fn inicio_ativo() -> bool {
    let Some(chave) = abrir_chave(KEY_READ) else { return false };
    let r = RegQueryValueExW(chave, largo(NOME_INICIO).as_ptr(), null_mut(), null_mut(), null_mut(), null_mut());
    RegCloseKey(chave);
    r == 0
}

/// Liga ou desliga o início junto com o Windows (chave "Run" do usuário, sem precisar de admin).
pub(crate) unsafe fn definir_inicio(ligar: bool) {
    let Some(chave) = abrir_chave(KEY_WRITE) else {
        eprintln!("Aviso: não consegui acessar o registro do Windows.");
        return;
    };
    if ligar {
        let valor = largo(&comando_inicio());
        RegSetValueExW(
            chave, largo(NOME_INICIO).as_ptr(), 0, REG_SZ,
            valor.as_ptr() as *const u8, (valor.len() * 2) as u32,
        );
    } else {
        RegDeleteValueW(chave, largo(NOME_INICIO).as_ptr());
    }
    RegCloseKey(chave);
}

unsafe fn dados_bandeja(h: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = zeroed();
    d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = h;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = MSG_BANDEJA;
    d.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    for (i, c) in "ASCII Wall".encode_utf16().enumerate() {
        d.szTip[i] = c;
    }
    d
}

unsafe fn menu_bandeja(h: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    AppendMenuW(menu, MF_STRING, ID_CONFIG, largo("Configurações...").as_ptr());
    let marca = if inicio_ativo() { MF_CHECKED } else { MF_UNCHECKED };
    AppendMenuW(menu, MF_STRING | marca, ID_INICIAR, largo("Iniciar com o Windows").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, ID_SAIR, largo("Sair").as_ptr());
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(h); // sem isso o menu não fecha ao clicar fora
    let escolha = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
    PostMessageW(h, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match escolha as usize {
        ID_SAIR => {
            DestroyWindow(h);
        }
        ID_INICIAR => definir_inicio(!inicio_ativo()),
        ID_CONFIG => {
            crate::config::anotar("abrindo configurações");
            crate::configuracao::abrir(GetModuleHandleW(null()))
        }
        _ => {}
    }
}

unsafe extern "system" fn procedimento_bandeja(h: HWND, msg: UINT, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        MSG_BANDEJA => {
            let evento = (lp as u32) & 0xFFFF;
            if evento == WM_RBUTTONUP || evento == WM_CONTEXTMENU {
                menu_bandeja(h);
            }
            0
        }
        WM_DESTROY => {
            let d = dados_bandeja(h);
            Shell_NotifyIconW(NIM_DELETE, &d as *const _ as *mut _);
            let papel = JANELA.with(|j| j.get()) as HWND;
            if !papel.is_null() {
                DestroyWindow(papel); // encerra o laço de mensagens
            }
            0
        }
        _ => {
            // o Explorer reiniciou: recoloca o ícone
            if msg == RegisterWindowMessageW(largo("TaskbarCreated").as_ptr()) {
                let d = dados_bandeja(h);
                Shell_NotifyIconW(NIM_ADD, &d as *const _ as *mut _);
                return 0;
            }
            DefWindowProcW(h, msg, wp, lp)
        }
    }
}

unsafe fn criar_bandeja(instancia: winapi::shared::minwindef::HINSTANCE) -> HWND {
    let nome = largo("AsciiWallBandeja");
    let classe = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(procedimento_bandeja),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: nome.as_ptr(),
    };
    RegisterClassW(&classe);
    // janela só de mensagens: não aparece em lugar nenhum
    let h = CreateWindowExW(
        0, nome.as_ptr(), largo("ASCII Wall bandeja").as_ptr(), 0, 0, 0, 0, 0,
        HWND_MESSAGE, null_mut(), instancia, null_mut(),
    );
    if h.is_null() {
        return h;
    }
    BANDEJA.with(|b| b.set(h as isize));
    let d = dados_bandeja(h);
    if Shell_NotifyIconW(NIM_ADD, &d as *const _ as *mut _) == 0 {
        DestroyWindow(h);
        return null_mut();
    }
    h
}

pub fn executar(mut cena: Cena, modo: &str, solido: bool, gdi: bool, depurar: bool, abrir_config: bool) -> Result<(), String> {
    DEPURAR.store(depurar, Ordering::Relaxed);
    unsafe {
        SetProcessDPIAware(); // pixels reais, sem ampliação do Windows
        memoria("início");
        let w = GetSystemMetrics(SM_CXSCREEN) as u32;
        let h_tela = GetSystemMetrics(SM_CYSCREEN) as u32;
        let h = h_tela;
        // ao iniciar junto com o Windows, a área de trabalho pode demorar: tenta por até 30 s
        let mut tentativa = 0;
        let (fundo, acima) = loop {
            match achar_fundo(modo) {
                Ok(v) => break v,
                Err(e) if tentativa >= 30 => return Err(e),
                Err(_) => {
                    tentativa += 1;
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        };

        let instancia = GetModuleHandleW(null());
        let nome = largo("AsciiWallJanela");
        let classe = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(procedimento),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instancia,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: nome.as_ptr(),
        };
        if RegisterClassW(&classe) == 0 {
            return Err("não consegui registrar a janela".into());
        }
        let janela = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            nome.as_ptr(),
            largo("ASCII Wall").as_ptr(),
            WS_POPUP,
            0, 0, w as i32, h as i32,
            null_mut(), null_mut(), instancia, null_mut(),
        );
        if janela.is_null() {
            return Err("não consegui criar a janela".into());
        }

        // pendura a janela atrás dos ícones e a posiciona sobre o monitor principal
        let antigo = SetParent(janela, fundo);
        dep!("SetParent devolveu {:?} (erro do Windows: {})", antigo, GetLastError());
        SetWindowLongPtrW(janela, GWL_STYLE, (WS_CHILD | WS_VISIBLE) as isize);
        let x = -GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = -GetSystemMetrics(SM_YVIRTUALSCREEN);
        match acima {
            Some(h) => SetWindowPos(
                janela, h, x, y, w as i32, h_tela as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            ),
            None => SetWindowPos(
                janela, null_mut(), x, y, w as i32, h_tela as i32,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            ),
        };
        dep!("Nossa janela: {}", descrever(janela));
        dep!("Pai da nossa janela: {}", descrever(GetParent(janela)));
        dep!("Modo: {modo}.");
        crate::config::anotar("janela de fundo criada");

        let gpu = if gdi {
            None
        } else {
            match crate::render::Gpu::nova(janela as isize, w, h) {
                Ok(g) => {
                    dep!("Desenho pela placa de vídeo: {}", g.nome());
                    Some(g)
                }
                Err(e) => {
                    dep!("Placa de vídeo indisponível ({e}); usando o desenho antigo");
                    None
                }
            }
        };

        memoria("placa de vídeo pronta");
        cena.preparar(w, h);
        memoria("etapas preparadas");
        let mut buf = vec![0u8; (w * h * 4) as usize];
        if solido {
            // teste: tela toda em magenta, sem animação
            for px in buf.chunks_exact_mut(4) {
                px.copy_from_slice(&[255, 0, 255, 255]);
            }
        } else {
            cena.desenhar(&mut buf);
        }
        let intervalo = cena.opcoes.tempo.max(10) as UINT;
        APP.with(|a| *a.borrow_mut() = Some(Estado { cena, buf, w, h, gpu }));
        let tem_gpu = APP.with(|a| match a.borrow().as_ref() {
            Some(e) => match &e.gpu {
                Some(g) => {
                    g.mostrar(&e.buf);
                    true
                }
                None => false,
            },
            None => false,
        });
        if !tem_gpu {
            InvalidateRect(janela, null(), FALSE);
            UpdateWindow(janela);
            desenhar_agora(janela);
        }
        if !solido {
            SetTimer(janela, 1, intervalo, None);
        }
        // mostra de novo a ordem das janelas dentro do Progman, já com a nossa
        if DEPURAR.load(Ordering::Relaxed) {
            let mut depois: Vec<String> = Vec::new();
            let progman = FindWindowW(largo("Progman").as_ptr(), null());
            EnumChildWindows(progman, Some(listar_filhos), &mut depois as *mut Vec<String> as LPARAM);
            eprintln!("Ordem depois de posicionar (de cima para baixo):");
            for d in &depois {
                eprintln!("  {d}");
            }
        }

        // ícone na bandeja (janela invisível própria, para receber os cliques)
        JANELA.with(|j| j.set(janela as isize));
        let bandeja = criar_bandeja(instancia);
        if bandeja.is_null() {
            eprintln!("Aviso: não consegui criar o ícone da bandeja; use Ctrl+C para sair.");
        } else if !DEPURAR.load(Ordering::Relaxed) {
            eprintln!("ASCII Wall rodando. Para sair, clique com o botão direito no ícone da bandeja.");
            FreeConsole(); // fecha a janela preta; o papel de parede continua
        }
        if abrir_config {
            crate::configuracao::abrir(instancia);
        }

        crate::config::anotar("papel de parede: entrando no laço");
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    crate::config::anotar("papel de parede: saiu do laço");
    reiniciar();
    Ok(())
}
