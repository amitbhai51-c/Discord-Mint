// All handles, UI and WebView2 callbacks belong to the single STA thread.
use crate::{route, Route, PRODUCT};
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, LibraryLoader::*},
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
pub fn os_error() -> String {
    io::Error::last_os_error().to_string()
}
pub fn folder(id: &GUID) -> Result<PathBuf, String> {
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(id, 0, null_mut(), &mut p) < 0 || p.is_null() {
            return Err("Windows could not locate the user folder.".into());
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1
        }
        let s = OsString::from_wide(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p.cast());
        if s.is_empty() {
            return Err("The user folder is empty.".into());
        }
        Ok(PathBuf::from(s))
    }
}
pub fn data_dir() -> Result<PathBuf, String> {
    Ok(folder(&FOLDERID_LocalAppData)?.join("DiscordMint"))
}
pub fn install_dir() -> Result<PathBuf, String> {
    Ok(folder(&FOLDERID_LocalAppData)?.join(r"Programs\DiscordMint"))
}
pub struct Apartment;
impl Apartment {
    pub fn start() -> Result<Self, String> {
        unsafe {
            if CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) < 0 {
                return Err("Could not initialize Windows COM.".into());
            }
            Ok(Self)
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
pub fn dialog(hwnd: HWND, body: &str, style: u32) -> i32 {
    unsafe { MessageBoxW(hwnd, wide(body).as_ptr(), wide(PRODUCT).as_ptr(), style) }
}
pub fn report(msg: &str) {
    dialog(null_mut(), msg, MB_OK | MB_ICONERROR);
}
pub fn browser(uri: &str) {
    if route(uri) != Route::Block {
        unsafe {
            ShellExecuteW(
                null_mut(),
                wide("open").as_ptr(),
                wide(uri).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
    }
}
pub const fn rgb(c: u32) -> u32 {
    (c & 0xff) << 16 | (c & 0xff00) | ((c >> 16) & 0xff)
}
pub fn scale(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}
pub unsafe fn icon(size: i32) -> HICON {
    LoadImageW(
        GetModuleHandleW(null()),
        1usize as _,
        IMAGE_ICON,
        size,
        size,
        LR_SHARED,
    )
}
pub unsafe fn create(
    class: &str,
    title: &str,
    proc: WNDPROC,
    style: u32,
    w: i32,
    h: i32,
) -> Result<HWND, String> {
    let name = wide(class);
    let instance = GetModuleHandleW(null());
    let dpi = GetDpiForSystem().max(96);
    let wc = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: instance,
        hIcon: icon(scale(32, dpi)),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: name.as_ptr(),
        hbrBackground: CreateSolidBrush(rgb(0x0b1915)),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 {
        let error = GetLastError();
        DeleteObject(wc.hbrBackground);
        if error != ERROR_CLASS_ALREADY_EXISTS {
            return Err(io::Error::from_raw_os_error(error as i32).to_string());
        }
    }
    let mut work = RECT::default();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) == 0 {
        work.right = GetSystemMetrics(SM_CXSCREEN);
        work.bottom = GetSystemMetrics(SM_CYSCREEN);
    }
    let mut r = RECT {
        right: scale(w, dpi),
        bottom: scale(h, dpi),
        ..Default::default()
    };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    let width = (r.right - r.left).min(work.right - work.left);
    let height = (r.bottom - r.top).min(work.bottom - work.top);
    let hwnd = CreateWindowExW(
        0,
        name.as_ptr(),
        wide(title).as_ptr(),
        style,
        (work.left + work.right - width) / 2,
        (work.top + work.bottom - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return Err(os_error());
    }
    for (attr, v) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, 1u32),
        (DWMWA_CAPTION_COLOR, rgb(0x0b1915)),
        (DWMWA_TEXT_COLOR, rgb(0xf3fff8)),
    ] {
        DwmSetWindowAttribute(hwnd, attr as u32, (&v as *const u32).cast(), 4);
    }
    SendMessageW(
        hwnd,
        WM_SETICON,
        ICON_SMALL as usize,
        icon(scale(16, dpi)) as isize,
    );
    Ok(hwnd)
}
pub unsafe fn show(hwnd: HWND) {
    ShowWindow(
        hwnd,
        if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        },
    );
    SetForegroundWindow(hwnd);
}
pub unsafe fn dpi_change(hwnd: HWND, l: LPARAM) {
    let r = &*(l as *const RECT);
    SetWindowPos(
        hwnd,
        null_mut(),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
pub unsafe fn label(dc: HDC, s: &str, mut r: RECT, size: i32, bold: bool, color: u32, align: u32) {
    let f = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET as _,
        0,
        0,
        CLEARTYPE_QUALITY as _,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let old = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(dc, rgb(color));
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
pub unsafe fn fill(dc: HDC, r: &RECT, color: u32) {
    let brush = CreateSolidBrush(rgb(color));
    FillRect(dc, r, brush);
    DeleteObject(brush);
}
