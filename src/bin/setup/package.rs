use super::*;
use discord_mint::{
    install::{owned, publish, remove_files},
    CLASS, VERSION,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use windows_sys::Win32::{
    System::Registry::*,
    UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs},
};

const APP: &[u8] = include_bytes!(env!("MINT_PAYLOAD"));
const DLL: &[u8] = include_bytes!("../../../vendor/WebView2Loader.dll");
const NOTICE: &[u8] = include_bytes!("../../../THIRD-PARTY.txt");
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\DiscordMint";
const LINK: &str = "Discord Mint.lnk";
const SETUP: &str = "DiscordMintSetup.exe";
const APPLICATION: &str = "DiscordMint.exe";
const LOADER: &str = "WebView2Loader.dll";
const NOTICES: &str = "THIRD-PARTY.txt";
fn paths() -> Result<(PathBuf, PathBuf), String> {
    Ok((
        folder(&FOLDERID_Programs)?.join(LINK),
        folder(&FOLDERID_Desktop)?.join(LINK),
    ))
}
unsafe fn register(dir: &Path, size: u32) -> io::Result<()> {
    let app = dir.join(APPLICATION);
    let values = [
        ("DisplayName", PRODUCT.to_owned()),
        ("DisplayVersion", VERSION.to_owned()),
        ("DisplayIcon", app.display().to_string()),
        ("InstallLocation", dir.display().to_string()),
        (
            "UninstallString",
            format!("\"{}\" --uninstall", dir.join(SETUP).display()),
        ),
    ];
    let mut key = null_mut();
    let err = RegCreateKeyExW(
        HKEY_CURRENT_USER,
        wide(UNINSTALL).as_ptr(),
        0,
        null(),
        0,
        KEY_SET_VALUE,
        null(),
        &mut key,
        null_mut(),
    );
    if err != 0 {
        return Err(io::Error::from_raw_os_error(err as _));
    }
    let result = (|| {
        for (name, value) in values {
            let buf = wide(value);
            let rc = RegSetValueExW(
                key,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                buf.as_ptr().cast(),
                (buf.len() * 2) as _,
            );
            if rc != 0 {
                return Err(io::Error::from_raw_os_error(rc as _));
            }
        }
        for (name, value) in [
            ("NoModify", 1u32),
            ("NoRepair", 1u32),
            ("EstimatedSize", size),
        ] {
            let rc = RegSetValueExW(
                key,
                wide(name).as_ptr(),
                0,
                REG_DWORD,
                value.to_le_bytes().as_ptr(),
                4,
            );
            if rc != 0 {
                return Err(io::Error::from_raw_os_error(rc as _));
            }
        }
        Ok(())
    })();
    RegCloseKey(key);
    result
}
unsafe fn our_link(link: &Path, target: &Path) -> bool {
    let check = || -> windows::core::Result<bool> {
        let sh: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let f: IPersistFile = sh.cast()?;
        f.Load(PCWSTR(wide(link).as_ptr()), STGM_READ)?;
        let mut buf = vec![0u16; 32768];
        sh.GetPath(&mut buf, null_mut(), 4)?;
        let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Ok(String::from_utf16_lossy(&buf[..n]).eq_ignore_ascii_case(&target.to_string_lossy()))
    };
    link.is_file() && check().unwrap_or(false)
}
unsafe fn shortcut(path: &Path, app: &Path) -> io::Result<()> {
    if path.exists() {
        if our_link(path, app) {
            return Ok(());
        }
        return Err(io::Error::other(format!(
            "A different shortcut already exists at {}.",
            path.display()
        )));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let create_link = || -> windows::core::Result<()> {
        let sh: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        sh.SetPath(PCWSTR(wide(app).as_ptr()))?;
        sh.SetDescription(PCWSTR(wide("Open Discord Web in Discord Mint").as_ptr()))?;
        if let Some(dir) = app.parent() {
            sh.SetWorkingDirectory(PCWSTR(wide(dir).as_ptr()))?;
        }
        sh.SetIconLocation(PCWSTR(wide(app).as_ptr()), 0)?;
        let f: IPersistFile = sh.cast()?;
        f.Save(PCWSTR(wide(path).as_ptr()), true)
    };
    create_link().map_err(|e| io::Error::other(e.to_string()))
}
unsafe fn require_closed() -> Result<(), String> {
    if !FindWindowW(wide(CLASS).as_ptr(), null()).is_null() {
        return Err("Quit Discord Mint from the tray icon, then try again.".into());
    }
    Ok(())
}
pub unsafe fn install(desktop: bool) -> Result<(), String> {
    require_closed()?;
    let dir = install_dir()?;
    let (start, desk) = paths()?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe.parent() == Some(&dir) {
        return Err("Run the installer from your Downloads folder.".into());
    }
    let setup = fs::read(exe).map_err(|e| e.to_string())?;
    let app = dir.join(APPLICATION);
    let payload = [
        (APPLICATION, APP),
        (LOADER, DLL),
        (NOTICES, NOTICE),
        (SETUP, setup.as_slice()),
    ];
    let size = payload
        .iter()
        .map(|f| f.1.len())
        .sum::<usize>()
        .div_ceil(1024) as u32;
    let mut links = vec![start];
    if desktop {
        links.push(desk);
    }
    let mut created = Vec::new();
    let fresh = !dir.exists();
    let mut reg_started = false;
    let result = publish(&dir, &payload, || {
        for link in &links {
            let existed = link.exists();
            shortcut(link, &app)?;
            if !existed {
                created.push(link);
            }
        }
        reg_started = true;
        register(&dir, size)
    });
    if let Err(e) = result {
        if fresh && reg_started && !dir.exists() {
            RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr());
        }
        if !owned(&dir) || !reg_started {
            for link in created {
                if our_link(link, &app) {
                    let _ = fs::remove_file(link);
                }
            }
        }
        return Err(format!("Setup could not finish.\n\n{e}"));
    }
    Ok(())
}
pub fn launch() -> Result<(), String> {
    let dir = install_dir()?;
    Command::new(dir.join(APPLICATION))
        .current_dir(dir)
        .spawn()
        .map_err(|e| format!("Discord Mint is installed but could not start. {e}"))?;
    Ok(())
}
pub unsafe fn uninstall() -> Result<(), String> {
    let dir = install_dir()?;
    if !owned(&dir) {
        return Err("No Discord Mint installation was found for this Windows account.".into());
    }
    if dialog(
        null_mut(),
        "Uninstall Discord Mint and remove its shortcuts?",
        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    ) != IDYES
    {
        return Ok(());
    }
    require_closed()?;
    let data = data_dir()?;
    let clear=data.exists() && dialog(null_mut(),"Also delete Discord Mint’s local Discord session, settings and cache? This signs you out of Discord Mint. Your Discord account and messages stay on Discord.",MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)==IDYES;
    let app = dir.join(APPLICATION);
    let (start, desk) = paths()?;
    let links = [start, desk]
        .into_iter()
        .filter(|p| our_link(p, &app))
        .collect::<Vec<_>>();
    let setup = dir.join(SETUP);
    // A running executable cannot be deleted. Move this copy out of Programs
    // while Windows still has its executable mapped, without scripts or elevation.
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if setup.exists()
        && me.canonicalize().map_err(|e| e.to_string())?
            == setup.canonicalize().map_err(|e| e.to_string())?
    {
        let tmp = std::env::temp_dir().join(format!(
            "DiscordMint-uninstalled-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::rename(&setup, &tmp)
            .map_err(|e| format!("Could not move setup to the temporary folder. {e}"))?;
        let _ = fs::remove_file(&tmp);
    }
    if let Err(e) = remove_files(&dir, &[APPLICATION, LOADER, NOTICES, SETUP]) {
        if !setup.exists() && dir.is_dir() {
            let _ = fs::copy(std::env::current_exe().unwrap_or(me), &setup);
        }
        return Err(format!(
            "Could not remove all application files. Close Discord Mint and try again. {e}"
        ));
    }
    for link in links {
        let _ = fs::remove_file(link);
    }
    let result = RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr());
    if result != 0 && result != ERROR_FILE_NOT_FOUND {
        return Err(format!("The app was removed. Windows could not remove its Installed apps entry (error {result})."));
    }
    if clear {
        let profile = data.join("WebView2");
        if profile.exists() {
            fs::remove_dir_all(&profile).map_err(|e| {
                format!(
                    "Discord Mint was uninstalled. Some local browser data remains at {}. {e}",
                    profile.display()
                )
            })?;
        }
        let _ = fs::remove_file(data.join("close-to-tray"));
        let _ = fs::remove_dir(data);
    }
    dialog(
        null_mut(),
        "Discord Mint was uninstalled.",
        MB_OK | MB_ICONINFORMATION,
    );
    Ok(())
}
