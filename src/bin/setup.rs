#![windows_subsystem = "windows"]
use discord_mint::{win::*, PRODUCT};
use std::{
    cell::Cell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};
#[path = "setup/package.rs"]
mod package;
const MAIN: i32 = 31;
const CANCEL: i32 = 32;
const LINK: i32 = 33;
const BG: u32 = 0x0b1915;
const FG: u32 = 0xf6fff9;
thread_local! {
    static INSTALLED:Cell<bool>=const{Cell::new(false)};
    static DESKTOP:Cell<bool>=const{Cell::new(true)};
    static BUSY:Cell<bool>=const{Cell::new(false)};
}
unsafe fn layout(h: HWND) {
    let d = GetDpiForWindow(h);
    let s = |v| scale(v, d);
    for (id, x, y, w, t) in [
        (MAIN, 330, 307, 178, 42),
        (CANCEL, 229, 307, 91, 42),
        (LINK, 31, 225, 360, 32),
    ] {
        MoveWindow(GetDlgItem(h, id), s(x), s(y), s(w), s(t), 1);
    }
}
unsafe fn make_button(h: HWND, id: i32, name: &str) -> Result<(), String> {
    let b = CreateWindowExW(
        0,
        wide("BUTTON").as_ptr(),
        wide(name).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
        0,
        0,
        0,
        0,
        h,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    if b.is_null() {
        return Err(os_error());
    }
    Ok(())
}
unsafe fn rounded(dc: HDC, r: RECT, color: u32, diam: i32) {
    let brush = CreateSolidBrush(rgb(color));
    let old = SelectObject(dc, brush);
    let pen = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, diam, diam);
    SelectObject(dc, old);
    SelectObject(dc, pen);
    DeleteObject(brush);
}
unsafe fn draw(h: HWND, item: &DRAWITEMSTRUCT) {
    let dc = item.hDC;
    let mut r = item.rcItem;
    let d = GetDpiForWindow(h);
    let s = |n| scale(n, d);
    let pressed = item.itemState & ODS_SELECTED != 0;
    let id = item.CtlID as i32;
    fill(dc, &r, BG);
    if id == LINK {
        let on = DESKTOP.get();
        let box_r = RECT {
            left: s(2),
            top: s(7),
            right: s(20),
            bottom: s(25),
        };
        rounded(dc, box_r, if on { 0x62e5b0 } else { 0x759487 }, s(8));
        if !on {
            rounded(
                dc,
                RECT {
                    left: s(3),
                    top: s(8),
                    right: s(19),
                    bottom: s(24),
                },
                BG,
                s(6),
            );
        } else {
            let pen = CreatePen(PS_SOLID, s(2), rgb(0x08241a));
            let old = SelectObject(dc, pen);
            MoveToEx(dc, s(6), s(16), null_mut());
            LineTo(dc, s(10), s(20));
            LineTo(dc, s(16), s(12));
            SelectObject(dc, old);
            DeleteObject(pen);
        }
        r.left = s(31);
        label(
            dc,
            "Create a desktop shortcut",
            r,
            s(15),
            false,
            0xd8ede4,
            DT_LEFT,
        );
    } else {
        let primary = id == MAIN;
        let color = match (primary, pressed) {
            (true, false) => 0x73edbc,
            (true, true) => 0x43d39a,
            (false, false) => 0x1e342e,
            _ => 0x2a483e,
        };
        rounded(dc, r, color, s(16));
        let text = match (primary, INSTALLED.get()) {
            (true, false) => "Install Discord Mint",
            (true, true) => "Open Discord Mint",
            (false, false) => "Cancel",
            _ => "Close",
        };
        label(
            dc,
            text,
            r,
            s(15),
            true,
            if primary { 0x052219 } else { FG },
            DT_CENTER,
        );
    }
    if item.itemState & ODS_FOCUS != 0 && id == LINK {
        DrawFocusRect(dc, &r);
    }
    if item.itemState & ODS_FOCUS != 0 && id != LINK {
        let mark = RECT {
            left: r.right / 2 - s(10),
            right: r.right / 2 + s(10),
            top: r.bottom - s(6),
            bottom: r.bottom - s(4),
        };
        rounded(dc, mark, if id == MAIN { 0x227454 } else { 0x9fcdc0 }, s(2));
    }
}
// The header is drawn at the current monitor's resolution. No network assets.
fn banner(w: i32, t: i32) -> Vec<u32> {
    let mut pixels = Vec::with_capacity((w * t) as usize);
    for j in 0..t {
        for i in 0..w {
            let x = i as f32 / w as f32 * 540.;
            let y = j as f32 / t as f32 * 118.;
            let rad = ((x - 449.).powi(2) + (y - 135.).powi(2)).sqrt();
            let bloom = (-(rad / 145.).powi(2)).exp();
            let glow = (-(((x - 365.) / 112.).powi(2) + ((y + 10.) / 92.).powi(2))).exp();
            let mut a = 0f32;
            for n in 0..5 {
                let delta = (rad - 55. - n as f32 * 27.).abs();
                a += ((1.1 - delta) * 1.1).clamp(0., 1.) * 0.33;
            }
            for (cx, cy, r) in [
                (415., 60.4, 4.),
                (497., 37.1, 3.),
                (320., 80.6, 2.25),
                (470., 84.2, 2.5),
            ] {
                let z = (x - cx).hypot(y - cy);
                a += (r + 0.45 - z).clamp(0., 1.) + 0.36 * (-(z / 10.).powi(2)).exp();
            }
            let channel = |base: f32, b: f32, g: f32, accent: f32| {
                (base + b * bloom + g * glow + a * accent).min(255.) as u32
            };
            pixels.push(
                (channel(9., 3., 5., 126.) << 16)
                    | (channel(50., 75., 53., 180.) << 8)
                    | channel(38., 49., 40., 147.),
            );
        }
    }
    pixels
}
unsafe fn paint(h: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let target = BeginPaint(h, &mut ps);
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    let dc = CreateCompatibleDC(target);
    let bm = CreateCompatibleBitmap(target, r.right, r.bottom);
    let old = SelectObject(dc, bm);
    let d = GetDpiForWindow(h);
    let s = |n| scale(n, d);
    let rect = |x, y, right, bottom| RECT {
        left: s(x),
        top: s(y),
        right: s(right),
        bottom: s(bottom),
    };
    fill(dc, &r, BG);
    let t = s(118);
    let img = banner(r.right, t);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: r.right,
            biHeight: -t,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    SetDIBitsToDevice(
        dc,
        0,
        0,
        r.right as _,
        t as _,
        0,
        0,
        0,
        t as _,
        img.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
    DrawIconEx(
        dc,
        s(30),
        s(27),
        icon(s(64)),
        s(64),
        s(64),
        0,
        null_mut(),
        DI_NORMAL,
    );
    label(
        dc,
        "Discord Mint",
        rect(108, 22, 395, 68),
        s(33),
        true,
        FG,
        DT_LEFT,
    );
    label(
        dc,
        "Unofficial Discord Web client",
        rect(110, 64, 396, 91),
        s(16),
        false,
        0xc1edda,
        DT_LEFT,
    );
    let (title, sub, second) = if INSTALLED.get() {
        (
            "Discord Mint is installed",
            "Sign in on Discord’s own page with your existing account.",
            "Open Discord Mint again from the Start menu.",
        )
    } else {
        (
            "Install Discord Mint",
            "Open Discord Web in a dedicated window with WebView2.",
            "Installs for your Windows account only.",
        )
    };
    label(dc, title, rect(32, 135, 518, 171), s(23), true, FG, DT_LEFT);
    label(
        dc,
        sub,
        rect(33, 176, 522, 199),
        s(15),
        false,
        0xb4cfc3,
        DT_LEFT,
    );
    label(
        dc,
        second,
        rect(33, 199, 520, 222),
        s(15),
        false,
        0xb4cfc3,
        DT_LEFT,
    );
    if INSTALLED.get() {
        label(
            dc,
            "Ready to open",
            rect(33, 227, 520, 258),
            s(15),
            true,
            0x7fe3c1,
            DT_LEFT,
        );
    }
    fill(dc, &rect(32, 282, 508, 283), 0x244437);
    label(
        dc,
        "Windows x64  •  v1.1.0",
        rect(33, 304, 227, 352),
        s(13),
        false,
        0x9cbeb1,
        DT_LEFT,
    );
    BitBlt(target, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bm);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
unsafe fn action(h: HWND, id: i32) {
    if BUSY.get() {
        return;
    }
    match id {
        CANCEL => {
            DestroyWindow(h);
        }
        LINK => {
            DESKTOP.set(!DESKTOP.get());
            let status = if DESKTOP.get() {
                "checked"
            } else {
                "unchecked"
            };
            SetDlgItemTextW(
                h,
                LINK,
                wide(format!("Create a desktop shortcut, {status}")).as_ptr(),
            );
            InvalidateRect(GetDlgItem(h, LINK), null(), 0);
        }
        MAIN => {
            BUSY.set(true);
            if INSTALLED.get() {
                match package::launch() {
                    Ok(()) => {
                        DestroyWindow(h);
                    }
                    Err(e) => {
                        dialog(h, &e, MB_ICONERROR);
                    }
                }
            } else {
                match package::install(DESKTOP.get()) {
                    Ok(()) => {
                        INSTALLED.set(true);
                        ShowWindow(GetDlgItem(h, LINK), SW_HIDE);
                        SetDlgItemTextW(h, MAIN, wide("Open Discord Mint").as_ptr());
                        SetDlgItemTextW(h, CANCEL, wide("Close").as_ptr());
                        SetFocus(GetDlgItem(h, MAIN));
                        InvalidateRect(h, null(), 0);
                    }
                    Err(e) => {
                        dialog(h, &e, MB_ICONERROR);
                    }
                }
            }
            BUSY.set(false);
        }
        _ => {}
    }
}
unsafe extern "system" fn wnd(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_DRAWITEM if l != 0 => {
            draw(h, &*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_DPICHANGED => {
            dpi_change(h, l);
            layout(h);
            InvalidateRect(h, null(), 0);
        }
        WM_CLOSE => action(h, CANCEL),
        WM_COMMAND if w >> 16 == BN_CLICKED as usize => action(h, (w & 0xffff) as _),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
unsafe fn run() -> Result<(), String> {
    let _com = Apartment::start()?;
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--uninstall")
    {
        return package::uninstall();
    }
    let class = "DiscordMint.Setup.1";
    let other = FindWindowW(wide(class).as_ptr(), null());
    if !other.is_null() {
        show(other);
        return Ok(());
    }
    let h = create(
        class,
        &format!("{PRODUCT} Setup"),
        Some(wnd),
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
        540,
        376,
    )?;
    make_button(h, MAIN, "Install Discord Mint")?;
    make_button(h, CANCEL, "Cancel")?;
    make_button(h, LINK, "Create a desktop shortcut, checked")?;
    layout(h);
    show(h);
    SetFocus(GetDlgItem(h, MAIN));
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_KEYDOWN {
            match msg.wParam as u16 {
                VK_TAB => {
                    let next =
                        GetNextDlgTabItem(h, GetFocus(), (GetKeyState(VK_SHIFT as _) < 0) as _);
                    SetFocus(next);
                    continue;
                }
                VK_RETURN => {
                    if msg.lParam & (1 << 30) == 0 {
                        action(h, GetDlgCtrlID(GetFocus()));
                    }
                    continue;
                }
                VK_ESCAPE => {
                    action(h, CANCEL);
                    continue;
                }
                _ => {}
            }
        }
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
