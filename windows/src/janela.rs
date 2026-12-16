//! Parte do Windows: cria uma janela atrás dos ícones da área de trabalho e a desenha.
use crate::nucleo::Cena;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use winapi::shared::minwindef::{BOOL, FALSE, LPARAM, LRESULT, TRUE, UINT, WPARAM};
use winapi::ctypes::c_void;
use winapi::shared::windef::{HDC, HWND, RECT};
use winapi::um::errhandlingapi::GetLastError;
use winapi::um::libloaderapi::GetModuleHandleW;
use winapi::um::wingdi::{StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY};
use winapi::um::winuser::*;

#[link(name = "shell32")]
extern "system" {
    fn SHQueryUserNotificationState(estado: *mut i32) -> i32;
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

fn largo(s: &str) -> Vec<u16> {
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

    eprintln!("Progman: {}", descrever(progman));
    let mut filhos: Vec<String> = Vec::new();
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

    let dentro = FindWindowExW(progman, null_mut(), largo("WorkerW").as_ptr(), null());
    let defview = FindWindowExW(progman, null_mut(), largo("SHELLDLL_DefView").as_ptr(), null());
    let mut irmao: HWND = null_mut();
    EnumWindows(Some(procurar), &mut irmao as *mut HWND as LPARAM);

    match modo {
        "filho" if !dentro.is_null() => Ok((dentro, None)),
        "irmao" if !irmao.is_null() => Ok((irmao, None)),
        "topo" => Ok((progman, Some(HWND_TOP))),
        "progman" => Ok((progman, Some(if defview.is_null() { HWND_BOTTOM } else { defview }))),
        "auto" if !dentro.is_null() => Ok((dentro, None)),
        "auto" if !irmao.is_null() => Ok((irmao, None)),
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
                if e.cena.animado() {
                    SetTimer(janela, 1, 1000 / e.cena.opcoes.fps as UINT, None);
                }
            }
        } else {
            e.cena.animar();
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

pub fn executar(mut cena: Cena, modo: &str, solido: bool, gdi: bool) -> Result<(), String> {
    unsafe {
        SetProcessDPIAware(); // pixels reais, sem ampliação do Windows
        let w = GetSystemMetrics(SM_CXSCREEN) as u32;
        let h_tela = GetSystemMetrics(SM_CYSCREEN) as u32;
        let h = h_tela;
        let (fundo, acima) = achar_fundo(modo)?;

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
        eprintln!("SetParent devolveu {:?} (erro do Windows: {})", antigo, GetLastError());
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
        eprintln!("Nossa janela: {}", descrever(janela));
        eprintln!("Pai da nossa janela: {}", descrever(GetParent(janela)));
        eprintln!("Modo: {modo}. Rodando; aperte Ctrl+C para sair.");

        let gpu = if gdi {
            None
        } else {
            match crate::render::Gpu::nova(janela as isize, w, h) {
                Ok(g) => {
                    eprintln!("Desenho pela placa de vídeo: {}", g.nome());
                    Some(g)
                }
                Err(e) => {
                    eprintln!("Placa de vídeo indisponível ({e}); usando o desenho antigo");
                    None
                }
            }
        };

        cena.preparar(w, h);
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
        let mut depois: Vec<String> = Vec::new();
        let progman = FindWindowW(largo("Progman").as_ptr(), null());
        EnumChildWindows(progman, Some(listar_filhos), &mut depois as *mut Vec<String> as LPARAM);
        eprintln!("Ordem depois de posicionar (de cima para baixo):");
        for d in &depois {
            eprintln!("  {d}");
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
