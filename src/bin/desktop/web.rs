// Only the official HTTPS origin is hosted. The host has no script bridge,
// token handling, password form, injected JavaScript or browser extensions.
use super::*;
use discord_mint::{route, Route};
use std::{path::Path, sync::mpsc};
use windows::{
    core::{Error as WinError, Result as WinResult},
    Win32::Foundation::{E_POINTER, HWND as WinHwnd},
};
type Pending = (
    HWND,
    ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2Deferral,
);
thread_local! {static PENDING:RefCell<Vec<Pending>>=const{RefCell::new(Vec::new())};}

type EnvironmentReady = mpsc::Receiver<WinResult<ICoreWebView2Environment>>;

pub unsafe fn prepare(profile: &Path) -> WinResult<EnvironmentReady> {
    let (tx, rx) = mpsc::channel();
    let handler =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |res, env| {
            let _ = tx.send(res.and_then(|_| env.ok_or_else(|| WinError::from(E_POINTER))));
            Ok(())
        }));
    CreateCoreWebView2EnvironmentWithOptions(
        PCWSTR::null(),
        PCWSTR(wide(profile).as_ptr()),
        None,
        &handler,
    )?;
    Ok(rx)
}

pub unsafe fn start(h: HWND, rx: EnvironmentReady) -> webview2_com::Result<()> {
    let env = wait_with_pump(rx)??;
    let (tx, rx) = mpsc::channel();
    let handler =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, ctrl| {
            let _ = tx.send(res.and_then(|_| ctrl.ok_or_else(|| WinError::from(E_POINTER))));
            Ok(())
        }));
    env.CreateCoreWebView2Controller(WinHwnd(h), &handler)?;
    let c = wait_with_pump(rx)??;
    let web = configure(h, &c)?;
    VIEWS.with_borrow_mut(|v| v.insert(h, c.clone()));
    resize(h);
    web.Navigate(PCWSTR(wide(HOME).as_ptr()))?;
    let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    Ok(())
}

// Keep notification decisions on the UI loop. Modal calls inside WebView2
// event handlers would reenter the browser and can stall the entire window.
pub unsafe fn prompt(h: HWND) {
    let task = PENDING.with_borrow_mut(|q| q.iter().position(|t| t.0 == h).map(|i| q.remove(i)));
    if let Some((_, a, d)) = task {
        let allow=dialog(h,"Allow discord.com to show Windows notifications while Discord Mint is running? Notifications can include message previews.",MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION)==IDYES;
        let _ = a.SetState(if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        });
        let _ = d.Complete();
    }
}
pub unsafe fn cancel_prompts(h: HWND) {
    let mut remaining = Vec::new();
    let list = PENDING.with_borrow_mut(std::mem::take);
    for (win, a, d) in list {
        if win == h {
            let _ = a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
            let _ = d.Complete();
        } else {
            remaining.push((win, a, d));
        }
    }
    PENDING.with_borrow_mut(|p| p.extend(remaining));
}
unsafe fn permissions(h: HWND, w: &ICoreWebView2) -> WinResult<()> {
    let mut token = 0;
    w.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut uri = PWSTR::null();
                a.Uri(&mut uri)?;
                let uri = CoTaskMemPWSTR::from(uri).to_string();
                if route(&uri) != Route::Discord {
                    return a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                }
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                a.PermissionKind(&mut kind)?;
                match kind {
                    COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => {
                        let d = a.GetDeferral()?;
                        if PostMessageW(h, ASK, 0, 0) != 0 {
                            PENDING.with_borrow_mut(|q| q.push((h, a, d)));
                        } else {
                            let _ = a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                            d.Complete()?;
                        }
                    }
                    COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION
                    | COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => {
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?
                    }
                    // Keep the standard per-site WebView2 prompts for camera, mic,
                    // clipboard and the default browser behavior for other features.
                    _ => {}
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    Ok(())
}
unsafe fn popup(web: &ICoreWebView2, a: ICoreWebView2NewWindowRequestedEventArgs) -> WinResult<()> {
    let env = web.cast::<ICoreWebView2_2>()?.Environment()?;
    let Ok(child) = create(
        "DiscordMint.Popout.1",
        "Discord Mint • Discord",
        Some(wnd),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        900,
        585,
    ) else {
        return Ok(());
    };
    let d = a.GetDeferral()?;
    let deferred = d.clone();
    let cb = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, ctrl| {
        let result = (|| -> WinResult<()> {
            res?;
            let c = ctrl.ok_or_else(|| WinError::from(E_POINTER))?;
            let web = configure(child, &c)?;
            a.SetNewWindow(&web)?;
            VIEWS.with_borrow_mut(|v| v.insert(child, c));
            show(child);
            resize(child);
            Ok(())
        })();
        if result.is_err() {
            DestroyWindow(child);
        }
        deferred.Complete()
    }));
    if env
        .CreateCoreWebView2Controller(WinHwnd(child), &cb)
        .is_err()
    {
        DestroyWindow(child);
        d.Complete()?;
    }
    Ok(())
}
unsafe fn navigation(h: HWND, w: &ICoreWebView2) -> WinResult<()> {
    let mut token = 0;
    w.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut uri = PWSTR::null();
                a.Uri(&mut uri)?;
                let uri = CoTaskMemPWSTR::from(uri).to_string();
                if !primary(h) && uri == "about:blank" {
                    return Ok(());
                }
                let route = route(&uri);
                if route != Route::Discord {
                    a.SetCancel(true)?;
                    let mut user = BOOL::default();
                    a.IsUserInitiated(&mut user)?;
                    if user.as_bool() && route == Route::Browser {
                        browser(&uri);
                    }
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    w.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |sender, args| {
            if let (Some(web), Some(a)) = (sender, args) {
                a.SetHandled(true)?;
                let mut ptr = PWSTR::null();
                let mut user = BOOL::default();
                a.IsUserInitiated(&mut user)?;
                a.Uri(&mut ptr)?;
                let uri = CoTaskMemPWSTR::from(ptr).to_string();
                if user.as_bool() {
                    let route = route(&uri);
                    if primary(h)
                        && (route == Route::Discord || uri == "about:blank" || uri.is_empty())
                    {
                        popup(&web, a)?;
                    } else if route != Route::Block {
                        browser(&uri);
                    }
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    if let Ok(w) = w.cast::<ICoreWebView2_18>() {
        w.add_LaunchingExternalUriScheme(
            &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
                if let Some(a) = args {
                    a.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    if !primary(h) {
        w.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                PostMessageW(h, WM_CLOSE, 0, 0);
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
unsafe fn hotkeys(h: HWND, c: &ICoreWebView2Controller) -> WinResult<()> {
    let mut token = 0;
    c.add_AcceleratorKeyPressed(
        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(a) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            a.KeyEventKind(&mut kind)?;
            if !matches!(
                kind,
                COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN | COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            ) {
                return Ok(());
            }
            let mut key = 0;
            a.VirtualKey(&mut key)?;
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let alt = GetKeyState(VK_MENU as i32) < 0;
            let shift = GetKeyState(VK_SHIFT as i32) < 0;
            let cmd = match (ctrl, alt, key as u16) {
                (false, false, VK_F11) => CMD_FULL,
                (false, false, VK_F5) => CMD_RELOAD,
                (true, false, VK_R) if !shift => CMD_RELOAD,
                (true, false, VK_Q) if !shift => CMD_QUIT,
                (true, false, VK_ADD | VK_OEM_PLUS) => CMD_IN,
                (true, false, VK_SUBTRACT | VK_OEM_MINUS) => CMD_OUT,
                (true, false, VK_0 | VK_NUMPAD0) => CMD_RESET,
                (false, true, VK_LEFT) => CMD_BACK,
                (false, true, VK_RIGHT) => CMD_FORWARD,
                _ => return Ok(()),
            };
            a.SetHandled(true)?;
            PostMessageW(h, WM_COMMAND, cmd, 0);
            Ok(())
        })),
        &mut token,
    )
}
unsafe fn configure(h: HWND, c: &ICoreWebView2Controller) -> WinResult<ICoreWebView2> {
    let web = c.CoreWebView2()?;
    let settings = web.Settings()?;
    settings.SetAreDevToolsEnabled(false)?;
    settings.SetAreHostObjectsAllowed(false)?;
    settings.SetIsWebMessageEnabled(false)?;
    settings.SetIsStatusBarEnabled(false)?;
    if let Ok(settings) = settings.cast::<ICoreWebView2Settings4>() {
        settings.SetIsPasswordAutosaveEnabled(false)?;
        settings.SetIsGeneralAutofillEnabled(false)?;
    }
    if let Ok(c) = c.cast::<ICoreWebView2Controller2>() {
        let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 255,
            R: 11,
            G: 25,
            B: 21,
        });
    }
    let mut token = 0;
    navigation(h, &web)?;
    permissions(h, &web)?;
    hotkeys(h, c)?;
    if primary(h) {
        web.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                if let (Some(start), Some(sender), Some(a)) = (LAUNCH.get(), sender, args) {
                    let mut ok = BOOL::default();
                    a.IsSuccess(&mut ok)?;
                    if ok.as_bool() {
                        let mut url = PWSTR::null();
                        sender.Source(&mut url)?;
                        if route(&CoTaskMemPWSTR::from(url).to_string()) == Route::Discord {
                            FIRST_PAGE_MS.set(Some(start.elapsed().as_millis()));
                            LAUNCH.set(None);
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    web.add_DocumentTitleChanged(
        &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(sender) = sender {
                let mut s = PWSTR::null();
                sender.DocumentTitle(&mut s)?;
                let title = CoTaskMemPWSTR::from(s).to_string();
                let title = title
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect::<String>();
                let t = if title.is_empty() {
                    PRODUCT.to_owned()
                } else {
                    format!("Discord Mint   •   {title}")
                };
                SetWindowTextW(h, wide(t).as_ptr());
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
            if let Some(sender) = sender {
                let mut yes = BOOL::default();
                sender.ContainsFullScreenElement(&mut yes)?;
                PostMessageW(h, WEB_FULL, yes.as_bool() as _, 0);
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                a.ProcessFailedKind(&mut kind)?;
                match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                        PostMessageW(h, FAILED, 1, 0);
                    }
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                        PostMessageW(h, FAILED, 0, 0);
                    }
                    _ => {}
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    Ok(web)
}
