//! Native Win32 system tray icon (`Shell_NotifyIconW`) on a dedicated message-pump thread.

use super::{enqueue_tray_action, TrayAction};
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
    TrackPopupMenu, TranslateMessage, HICON, IDI_APPLICATION, LR_DEFAULTCOLOR, MF_SEPARATOR,
    MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_QUERYENDSESSION,
    WM_RBUTTONUP, WNDCLASSW, WINDOW_EX_STYLE, WINDOW_STYLE,
};

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_TRAY_SHUTDOWN: u32 = WM_APP + 2;
const TRAY_UID: u32 = 1;
const CMD_OPEN: u32 = 1001;
const CMD_QUIT: u32 = 1002;
const CLASS_NAME: &str = "BlinkIMTrayWindowClass";
const ICON_PNG: &[u8] = include_bytes!("../../../../assets/blinkim-windows.png");

struct TrayLabels {
    open: String,
    quit: String,
}

static LABELS: OnceLock<Mutex<TrayLabels>> = OnceLock::new();
static TRAY_HWND: OnceLock<Mutex<Option<isize>>> = OnceLock::new();
static STARTED: OnceLock<()> = OnceLock::new();

fn labels_slot() -> &'static Mutex<TrayLabels> {
    LABELS.get_or_init(|| {
        Mutex::new(TrayLabels {
            open: "Open BlinkIM".to_string(),
            quit: "Quit BlinkIM".to_string(),
        })
    })
}

fn hwnd_slot() -> &'static Mutex<Option<isize>> {
    TRAY_HWND.get_or_init(|| Mutex::new(None))
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load_tray_icon() -> (HICON, bool) {
    // Windows Vista+ accepts raw PNG bytes directly in CreateIconFromResourceEx.
    let created = unsafe {
        CreateIconFromResourceEx(ICON_PNG, true, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR)
    };
    if let Ok(hicon) = created {
        return (hicon, true);
    }
    let fallback = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    (fallback, false)
}

fn make_nid(hwnd: HWND, hicon: HICON) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: hicon,
        ..Default::default()
    };
    let tip: Vec<u16> = "BlinkIM".encode_utf16().collect();
    let len = tip.len().min(nid.szTip.len().saturating_sub(1));
    nid.szTip[..len].copy_from_slice(&tip[..len]);
    nid
}

fn show_context_menu(hwnd: HWND) {
    let (open_lbl, quit_lbl) = labels_slot()
        .lock()
        .map(|g| (g.open.clone(), g.quit.clone()))
        .unwrap_or_else(|_| ("Open BlinkIM".to_string(), "Quit BlinkIM".to_string()));
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };
        let open_w = to_wide_null(&open_lbl);
        let quit_w = to_wide_null(&quit_lbl);
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_OPEN as usize, PCWSTR(open_w.as_ptr()));
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(hmenu, MF_STRING, CMD_QUIT as usize, PCWSTR(quit_w.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            hmenu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(hmenu);

        match cmd.0 as u32 {
            CMD_OPEN => enqueue_tray_action(TrayAction::Show),
            CMD_QUIT => enqueue_tray_action(TrayAction::Quit),
            _ => {}
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event = (lparam.0 & 0xFFFF) as u32;
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => enqueue_tray_action(TrayAction::Show),
                WM_RBUTTONUP => show_context_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                enqueue_tray_action(TrayAction::Quit);
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // External close request (e.g. installer or Restart Manager) should exit the whole app.
            enqueue_tray_action(TrayAction::Quit);
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_TRAY_SHUTDOWN => {
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub(super) fn init(open_label: &str, quit_label: &str) {
    update_labels(open_label, quit_label);
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("blink-win-tray".into())
            .spawn(run_tray_loop);
    });
}

pub(super) fn update_labels(open_label: &str, quit_label: &str) {
    if let Ok(mut g) = labels_slot().lock() {
        g.open = open_label.to_string();
        g.quit = quit_label.to_string();
    }
}

pub(super) fn shutdown() {
    let raw = hwnd_slot().lock().ok().and_then(|mut g| g.take());
    if let Some(raw_hwnd) = raw {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut core::ffi::c_void);
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_UID,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = PostMessageW(Some(hwnd), WM_TRAY_SHUTDOWN, WPARAM(0), LPARAM(0));
        }
    }
}

fn run_tray_loop() {
    unsafe {
        let Ok(hinst) = GetModuleHandleW(None) else {
            return;
        };
        let class_w = to_wide_null(CLASS_NAME);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR(class_w.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_w.as_ptr()),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst.into()),
            None,
        ) else {
            return;
        };

        if let Ok(mut g) = hwnd_slot().lock() {
            *g = Some(hwnd.0 as isize);
        }

        let (hicon, owns_icon) = load_tray_icon();
        let nid = make_nid(hwnd, hicon);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        if owns_icon {
            let _ = DestroyIcon(hicon);
        }
        if let Ok(mut g) = hwnd_slot().lock() {
            *g = None;
        }
    }
}
