//! The tray supervisor's hidden window, and Win32 helpers the receiver shares.
use crate::{
    i18n::{self, tr},
    platform::wide,
    settings::Settings,
    supervisor::{self, Action},
};
use std::{
    io, ptr,
    sync::{OnceLock, mpsc},
    thread,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::*, WindowsAndMessaging::*},
};

const SUPERVISOR_CLASS: &str = "AirBridge.Rust.Supervisor";
const SHOW: usize = 101;
const RECONNECT: usize = 102;
const LOGS: usize = 103;
const EXIT: usize = 104;
const LANGUAGE_CHANGED: u32 = WM_APP + 4;
const TRAY: u32 = WM_APP + 3;
static ACTIONS: OnceLock<mpsc::Sender<Action>> = OnceLock::new();
static RECREATE_TRAY: OnceLock<u32> = OnceLock::new();

unsafe fn add_menu(menu: HMENU, id: usize, name: &str) {
    unsafe {
        AppendMenuW(menu, MF_STRING, id, wide(name).as_ptr());
    }
}
fn tray(hwnd: HWND, op: u32, message: Option<&str>) {
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = std::mem::size_of_val(&data) as u32;
        data.hWnd = hwnd;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY;
        data.hIcon = crate::icon::handle();
        let tip = wide("AirBridge");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        if let Some(message) = message {
            data.uFlags |= NIF_INFO;
            data.dwInfoFlags = NIIF_WARNING;
            let title = wide("AirBridge");
            data.szInfoTitle[..title.len()].copy_from_slice(&title);
            let text = wide(message);
            let n = text.len().min(data.szInfo.len() - 1);
            data.szInfo[..n].copy_from_slice(&text[..n]);
        }
        Shell_NotifyIconW(op, &data);
    }
}
pub fn shell(root: std::path::PathBuf) -> io::Result<()> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let mut settings =
            Settings::load(std::path::PathBuf::from(appdata).join("AirPlay-Windows/settings.ini"))?;
        i18n::initialize(&mut settings);
    }
    let (tx, rx) = mpsc::channel();
    ACTIONS.set(tx).ok();
    let hwnd = create(SUPERVISOR_CLASS, "AirBridge")?;
    RECREATE_TRAY
        .set(unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) })
        .ok();
    tray(hwnd, NIM_ADD, None);
    let raw = hwnd as usize;
    let worker = thread::spawn(move || supervisor::worker(root, rx, raw));
    message_loop();
    if let Some(tx) = ACTIONS.get() {
        let _ = tx.send(Action::Exit);
    }
    let _ = worker.join();
    tray(hwnd, NIM_DELETE, None);
    Ok(())
}
unsafe extern "system" fn shell_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if RECREATE_TRAY.get().is_some_and(|id| *id == msg) {
        tray(hwnd, NIM_ADD, None);
        return 0;
    }
    match msg {
        LANGUAGE_CHANGED => {
            i18n::set(wp);
            0
        }
        TRAY if lp as u32 == WM_LBUTTONDBLCLK => {
            crate::platform::focus();
            0
        }
        TRAY if lp as u32 == WM_RBUTTONUP || lp as u32 == WM_CONTEXTMENU => {
            unsafe {
                let menu = CreatePopupMenu();
                add_menu(menu, SHOW, tr("open_receiver"));
                add_menu(menu, RECONNECT, tr("restart_connection"));
                add_menu(menu, LOGS, tr("open_logs"));
                add_menu(menu, EXIT, tr("exit"));
                let mut p = POINT { x: 0, y: 0 };
                GetCursorPos(&mut p);
                SetForegroundWindow(hwnd);
                let choice = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    hwnd,
                    ptr::null(),
                ) as usize;
                DestroyMenu(menu);
                PostMessageW(hwnd, WM_COMMAND, choice, 0);
            }
            0
        }
        WM_COMMAND => {
            match wp & 0xffff {
                SHOW => crate::platform::focus(),
                RECONNECT => {
                    if let Some(tx) = ACTIONS.get() {
                        let _ = tx.send(Action::Restart);
                    }
                }
                LOGS => open_logs(),
                EXIT => {
                    if let Some(tx) = ACTIONS.get() {
                        let _ = tx.send(Action::Exit);
                    }
                }
                _ => {}
            }
            0
        }
        supervisor::FAILED => {
            tray(hwnd, NIM_MODIFY, Some(tr("receiver_stopped")));
            0
        }
        supervisor::STOPPED => {
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_CLOSE | WM_QUERYENDSESSION => {
            if let Some(tx) = ACTIONS.get() {
                let _ = tx.send(Action::Exit);
            }
            if msg == WM_QUERYENDSESSION { 1 } else { 0 }
        }
        WM_DESTROY => {
            tray(hwnd, NIM_DELETE, None);
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

pub fn open_logs() {
    if let Ok(root) = crate::root() {
        let _ = std::process::Command::new("explorer.exe")
            .arg(root.join("logs"))
            .spawn();
    }
}
/// Asks for administrator approval to allow local-subnet traffic on
/// Private/Domain profiles. Returns `false` when the rule was not requested.
pub fn allow_firewall(hwnd: HWND) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let params = format!(
        "advfirewall firewall add rule name=\"AirBridge Rust local network\" dir=in action=allow program=\"{}\" enable=yes profile=private,domain remoteip=localsubnet",
        exe.display()
    );
    let result = unsafe {
        ShellExecuteW(
            hwnd,
            wide("runas").as_ptr(),
            wide("netsh.exe").as_ptr(),
            wide(params).as_ptr(),
            ptr::null(),
            SW_HIDE,
        )
    };
    result as isize > 32
}
/// Tells the supervisor, which draws the tray menu, about a new language.
pub fn notify_language(index: usize) {
    unsafe {
        let shell = FindWindowW(wide(SUPERVISOR_CLASS).as_ptr(), ptr::null());
        if !shell.is_null() {
            PostMessageW(shell, LANGUAGE_CHANGED, index, 0);
        }
    }
}
fn create(class: &str, title: &str) -> io::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class = wide(class);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(shell_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hIcon: crate::icon::handle(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(title).as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1000,
            760,
            ptr::null_mut(),
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        if hwnd.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(hwnd)
        }
    }
}
fn message_loop() -> i32 {
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
            if result <= 0 {
                return if result == -1 { 1 } else { msg.wParam as i32 };
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
