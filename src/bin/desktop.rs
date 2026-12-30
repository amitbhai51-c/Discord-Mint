#![windows_subsystem = "windows"]
use discord_mint::{win::*, zoom, CLASS, HOME, PRODUCT, RUNTIME_PAGE};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    mem::size_of,
    ptr::{null, null_mut},
    time::Instant,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{Interface, BOOL, PCWSTR, PWSTR};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
#[path = "desktop/web.rs"]
mod web;

const TRAY: u32 = WM_APP + 1;
const ASK: u32 = WM_APP + 2;
const FAILED: u32 = WM_APP + 3;
const WEB_FULL: u32 = WM_APP + 4;
const CMD_SHOW: usize = 101;
const CMD_BACK: usize = 102;
const CMD_FORWARD: usize = 103;
const CMD_RELOAD: usize = 104;
const CMD_HOME: usize = 105;
const CMD_IN: usize = 106;
const CMD_OUT: usize = 107;
const CMD_RESET: usize = 108;
const CMD_FULL: usize = 109;
const CMD_TRAY: usize = 110;
const CMD_QUIT: usize = 111;
const CMD_HIDE: usize = 112;
const CMD_INFO: usize = 113;
const CMD_OPTIONS: usize = 0x1f10;
thread_local! {
    static LAUNCH:Cell<Option<Instant>>=const{Cell::new(None)};
    static FIRST_PAGE_MS:Cell<Option<u128>>=const{Cell::new(None)};
    static MAIN:Cell<HWND>=const{Cell::new(null_mut())};
    static VIEWS:RefCell<HashMap<HWND,ICoreWebView2Controller>>=RefCell::new(HashMap::new());
    static RESTORE:RefCell<HashMap<HWND,WINDOWPLACEMENT>>=RefCell::new(HashMap::new());
    static HAS_TRAY:Cell<bool>=const{Cell::new(false)};
    static HIDE_ON_CLOSE:Cell<bool>=const{Cell::new(false)};
    static TASKBAR:Cell<u32>=const{Cell::new(0)};
}
fn primary(h: HWND) -> bool {
    MAIN.get() == h
}
fn view(h: HWND) -> Option<ICoreWebView2Controller> {
    VIEWS.with_borrow(|vs| vs.get(&h).cloned())
}
unsafe fn resize(h: HWND) {
    if let Some(c) = view(h) {
        let visible = IsIconic(h) == 0 && IsWindowVisible(h) != 0;
        let mut r = RECT::default();
        if visible && GetClientRect(h, &mut r) != 0 {
            let _ = c.SetBounds(windows::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: r.right,
                bottom: r.bottom,
            });
        }
        let _ = c.SetIsVisible(visible);
    }
}
unsafe fn fullscreen(h: HWND, on: bool) {
    let active = RESTORE.with_borrow(|r| r.contains_key(&h));
    if on == active {
        return;
    }
    let style = GetWindowLongW(h, GWL_STYLE) as u32;
    if on {
        let mut wp = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as _,
            ..Default::default()
        };
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetWindowPlacement(h, &mut wp) == 0
            || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0
        {
            return;
        }
        RESTORE.with_borrow_mut(|r| r.insert(h, wp));
        let r = mi.rcMonitor;
        SetWindowLongW(h, GWL_STYLE, (style & !WS_OVERLAPPEDWINDOW) as i32);
        SetWindowPos(
            h,
            HWND_TOP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
        );
    } else if let Some(wp) = RESTORE.with_borrow_mut(|r| r.remove(&h)) {
        SetWindowLongW(h, GWL_STYLE, (style | WS_OVERLAPPEDWINDOW) as i32);
        SetWindowPlacement(h, &wp);
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
    }
}
unsafe fn tray(h: HWND, add: bool) {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: icon(16),
        ..Default::default()
    };
    let tip = wide("Discord Mint • Right-click for options");
    d.szTip[..tip.len()].copy_from_slice(&tip);
    let ok = Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &d) != 0;
    HAS_TRAY.set(add && ok);
    if add && !ok && IsWindowVisible(h) == 0 {
        show(h);
    }
}
unsafe fn menu(h: HWND) {
    let m = CreatePopupMenu();
    if m.is_null() {
        return;
    }
    for (id, title) in [
        (CMD_SHOW, "Show Discord Mint"),
        (CMD_HIDE, "Hide to tray"),
        (0, ""),
        (CMD_HOME, "Open Discord home"),
        (CMD_BACK, "Back\tAlt+Left"),
        (CMD_FORWARD, "Forward\tAlt+Right"),
        (CMD_RELOAD, "Reload\tCtrl+R"),
        (0, ""),
        (CMD_IN, "Zoom in\tCtrl++"),
        (CMD_OUT, "Zoom out\tCtrl+-"),
        (CMD_RESET, "Actual size\tCtrl+0"),
        (CMD_FULL, "Full screen\tF11"),
        (0, ""),
        (CMD_TRAY, "Close to tray"),
        (CMD_INFO, "About Discord Mint"),
        (CMD_QUIT, "Quit Discord Mint\tCtrl+Q"),
    ] {
        let mut f = if id == 0 { MF_SEPARATOR } else { MF_STRING };
        if id == CMD_TRAY && HIDE_ON_CLOSE.get()
            || id == CMD_FULL && RESTORE.with_borrow(|r| r.contains_key(&h))
        {
            f |= MF_CHECKED;
        }
        if matches!(id, CMD_HIDE | CMD_TRAY) && !HAS_TRAY.get() {
            f |= MF_GRAYED;
        }
        AppendMenuW(m, f, id, wide(title).as_ptr());
    }
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let cmd = TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, h, null());
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    if cmd != 0 {
        PostMessageW(h, WM_COMMAND, cmd as usize, 0);
    }
}
unsafe fn command(h: HWND, id: usize) {
    match id {
        CMD_SHOW => {
            show(h);
            resize(h);
        }
        CMD_HIDE if HAS_TRAY.get() => {
            ShowWindow(h, SW_HIDE);
            resize(h);
        }
        CMD_QUIT => {
            DestroyWindow(h);
        }
        CMD_FULL => fullscreen(h, !RESTORE.with_borrow(|r| r.contains_key(&h))),
        CMD_INFO => {
            let time = FIRST_PAGE_MS
                .get()
                .map(|ms| format!("{ms} ms"))
                .unwrap_or_else(|| "pending".into());
            let text = format!("Discord Mint   •   {}\n\nUnofficial Rust desktop host for Discord Web in Microsoft Edge WebView2.\n\nLaunch to first page load   •   {time}\nChat may take longer to connect.\n\nRight-click the tray icon for controls.", discord_mint::VERSION);
            dialog(h, &text, MB_OK | MB_ICONINFORMATION);
        }
        CMD_TRAY => {
            let new = !HIDE_ON_CLOSE.get();
            HIDE_ON_CLOSE.set(new);
            if let Ok(p) = data_dir() {
                let pref = p.join("close-to-tray");
                if new {
                    let _ = std::fs::write(pref, []);
                } else {
                    let _ = std::fs::remove_file(pref);
                }
            }
        }
        _ => {
            if let Some(c) = view(h) {
                if let Ok(w) = c.CoreWebView2() {
                    let _ = match id {
                        CMD_BACK => w.GoBack(),
                        CMD_FORWARD => w.GoForward(),
                        CMD_RELOAD => w.Reload(),
                        CMD_HOME => w.Navigate(PCWSTR(wide(HOME).as_ptr())),
                        CMD_IN | CMD_OUT | CMD_RESET => {
                            let mut z = 1.;
                            let _ = c.ZoomFactor(&mut z);
                            c.SetZoomFactor(zoom(
                                z,
                                match id {
                                    CMD_IN => 1,
                                    CMD_OUT => -1,
                                    _ => 0,
                                },
                            ))
                        }
                        _ => Ok(()),
                    };
                }
            }
        }
    }
}
unsafe extern "system" fn wnd(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg != 0 && msg == TASKBAR.get() && primary(h) {
        tray(h, true);
        return 0;
    }
    match msg {
        WM_DPICHANGED => dpi_change(h, l),
        WM_SIZE => resize(h),
        WM_MOVE => {
            if let Some(c) = view(h) {
                let _ = c.NotifyParentWindowPositionChanged();
            }
        }
        WM_SETFOCUS => {
            if let Some(c) = view(h) {
                let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if view(h).is_none() {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                fill(dc, &r, 0x0b1915);
                let d = GetDpiForWindow(h);
                let s = scale(64, d);
                DrawIconEx(
                    dc,
                    (r.right - s) / 2,
                    (r.bottom - s) / 2 - scale(20, d),
                    icon(s),
                    s,
                    s,
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
                r.top += scale(80, d);
                label(
                    dc,
                    "Opening Discord Mint…",
                    r,
                    scale(17, d),
                    true,
                    0xd6eee4,
                    DT_CENTER,
                );
            }
            EndPaint(h, &ps);
        }
        TRAY => match l as u32 {
            WM_LBUTTONUP => command(h, CMD_SHOW),
            WM_RBUTTONUP => menu(h),
            _ => {}
        },
        WM_SYSCOMMAND if w & 0xfff0 == CMD_OPTIONS => menu(h),
        WM_COMMAND => command(h, w & 0xffff),
        ASK => web::prompt(h),
        WEB_FULL => fullscreen(h, w != 0),
        FAILED => {
            if w == 1 {
                dialog(
                    h,
                    "WebView2 stopped. Please reopen Discord Mint.",
                    MB_ICONERROR,
                );
                DestroyWindow(h);
            } else if dialog(
                h,
                "The Discord page stopped responding. Reload the page?",
                MB_YESNO | MB_ICONWARNING,
            ) == IDYES
            {
                command(h, CMD_RELOAD);
            }
        }
        WM_CLOSE if primary(h) && HAS_TRAY.get() && HIDE_ON_CLOSE.get() => command(h, CMD_HIDE),
        WM_DESTROY => {
            web::cancel_prompts(h);
            let c = VIEWS.with_borrow_mut(|vs| vs.remove(&h));
            if let Some(c) = c {
                let _ = c.Close();
            }
            RESTORE.with_borrow_mut(|r| r.remove(&h));
            if primary(h) {
                tray(h, false);
                let others: Vec<_> = VIEWS.with_borrow(|v| v.keys().copied().collect());
                for win in others {
                    DestroyWindow(win);
                }
                PostQuitMessage(0);
            }
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
unsafe fn run() -> std::result::Result<(), String> {
    LAUNCH.set(Some(Instant::now()));
    let existing = FindWindowW(wide(CLASS).as_ptr(), null());
    if !existing.is_null() {
        show(existing);
        PostMessageW(existing, WM_COMMAND, CMD_SHOW, 0);
        return Ok(());
    }
    let _com = Apartment::start()?;
    let data = data_dir()?;
    let profile = data.join("WebView2");
    std::fs::create_dir_all(&profile)
        .map_err(|e| format!("Could not create the browser profile. {e}"))?;
    // Start the browser process while Windows builds the native shell.
    // Creating the environment also checks for the runtime on this path.
    let pending = match web::prepare(&profile) {
        Ok(pending) => pending,
        Err(e) if e.code().0 as u32 == 0x80070002 => {
            if dialog(null_mut(), "Discord Mint needs Microsoft Edge WebView2 Runtime. Open Microsoft’s download page? Install the Evergreen Runtime, then launch Discord Mint again.", MB_YESNO | MB_ICONINFORMATION) == IDYES {
                browser(RUNTIME_PAGE);
            }
            return Ok(());
        }
        Err(e) => return Err(format!("WebView2 could not start. {e}")),
    };
    HIDE_ON_CLOSE.set(data.join("close-to-tray").exists());
    let h = create(
        CLASS,
        PRODUCT,
        Some(wnd),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        1220,
        764,
    )?;
    MAIN.set(h);
    TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    let m = GetSystemMenu(h, 0);
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(
        m,
        MF_STRING,
        CMD_OPTIONS,
        wide("Discord Mint options…").as_ptr(),
    );
    show(h);
    UpdateWindow(h);
    if let Err(e) = web::start(h, pending) {
        if IsWindow(h) != 0 {
            DestroyWindow(h);
        }
        return if matches!(e, webview2_com::Error::TaskCanceled) {
            Ok(())
        } else {
            Err(format!("WebView2 could not open Discord. Check your WebView2 installation and try again.\n\n{e}"))
        };
    }
    tray(h, true);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(())
}
fn main() {
    if let Err(e) = unsafe { run() } {
        report(&e)
    }
}
