//! Parte do Windows: cria uma janela atrás dos ícones da área de trabalho e a desenha.
use crate::nucleo::Cena;
use std::cell::RefCell;
use winapi::ctypes::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use winapi::shared::minwindef::{BOOL, FALSE, LPARAM, LRESULT, TRUE, UINT, WPARAM};
use winapi::shared::windef::HWND;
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

/// Acha a janela que fica atrás dos ícones da área de trabalho.
unsafe fn achar_fundo() -> Result<HWND, String> {
    let progman = FindWindowW(largo("Progman").as_ptr(), null());
    if progman.is_null() {
        return Err("não encontrei a área de trabalho (Progman)".into());
    }
    // pede ao Explorer para criar o WorkerW
    let mut r: usize = 0;
    SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut r);
    // Windows 11 mais novo: o WorkerW fica dentro do Progman
    let dentro = FindWindowExW(progman, null_mut(), largo("WorkerW").as_ptr(), null());
    if !dentro.is_null() {
        return Ok(dentro);
    }
    // Windows 10 e 11 anteriores: o WorkerW é uma janela separada
    let mut achado: HWND = null_mut();
    EnumWindows(Some(procurar), &mut achado as *mut HWND as LPARAM);
    if achado.is_null() {
        Err("não encontrei onde colocar o papel de parede (WorkerW)".into())
    } else {
        Ok(achado)
    }
}

unsafe fn pintar(janela: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(janela, &mut ps);
    APP.with(|a| {
        if let Some(e) = a.borrow().as_ref() {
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
    });
    EndPaint(janela, &ps);
}

unsafe fn quadro(janela: HWND) {
    // não gasta nada enquanto há algo em tela cheia por cima
    if tela_cheia() {
        return;
    }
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
        InvalidateRect(janela, null(), FALSE);
    });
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

pub fn executar(mut cena: Cena) -> Result<(), String> {
    unsafe {
        SetProcessDPIAware(); // pixels reais, sem ampliação do Windows
        let w = GetSystemMetrics(SM_CXSCREEN) as u32;
        let h = GetSystemMetrics(SM_CYSCREEN) as u32;
        let fundo = achar_fundo()?;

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
        SetParent(janela, fundo);
        SetWindowLongPtrW(janela, GWL_STYLE, (WS_CHILD | WS_VISIBLE) as isize);
        let x = -GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = -GetSystemMetrics(SM_YVIRTUALSCREEN);
        SetWindowPos(
            janela, null_mut(), x, y, w as i32, h as i32,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );

        cena.preparar(w, h);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        cena.desenhar(&mut buf);
        let intervalo = cena.opcoes.tempo.max(10) as UINT;
        APP.with(|a| *a.borrow_mut() = Some(Estado { cena, buf, w, h }));
        InvalidateRect(janela, null(), FALSE);
        SetTimer(janela, 1, intervalo, None);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
