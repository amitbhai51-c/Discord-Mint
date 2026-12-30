<p align="center">
  <img src="assets/discord-mint.png" width="104" height="104" alt="Discord Mint icon">
</p>

<h1 align="center">Discord Mint</h1>

<p align="center">
  An unofficial app for Discord Web on Android and Windows
</p>

<p align="center">
  <a href="https://github.com/amitbhai51-c/Discord-Mint/releases/download/v1.2.0/DiscordMint-1.2.0.apk"><b>Android APK</b></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/amitbhai51-c/Discord-Mint/releases/download/v1.2.0/DiscordMintSetup.exe"><b>Windows x64</b></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/amitbhai51-c/Discord-Mint/releases/latest">All downloads and checksums</a>
</p>

Discord Mint opens [Discord Web](https://discord.com/app) so you can sign in with your usual Discord account and access your chats, friends and servers. This project is independent of Discord Inc. You can use the app without Nitro. Discord controls paid features and browser compatibility.

## Android

1. Download **DiscordMint-1.2.0.apk** and open it on your phone. The signed APK includes ARM64, ARMv7, x86 and x86-64. It requires Android 8.0 or later and an up-to-date Android System WebView.
2. Sign in on Discord’s page. Use landscape or pinch to zoom for more room.
3. Tap **⋮ → Page view** to change the desktop layout or try phone view. Discord may suggest its own app in phone view.

Rust handles URL routing, origin checks, the desktop browser identity and page sizing. A Java activity connects the Rust library to Android System WebView, the file picker and Android permission prompts. There is no native background notification service. Mobile browser support for login, voice, video and screen sharing varies.

## Windows

1. Download **DiscordMintSetup.exe** from [Releases](https://github.com/amitbhai51-c/Discord-Mint/releases/latest).
2. Choose **Install Discord Mint**. Setup adds a Start menu entry and an optional desktop shortcut for your Windows account.
3. Click **Open Discord Mint** and sign in on Discord’s page.

For the portable edition, extract the entire ZIP and run **DiscordMint.exe**. Keep **WebView2Loader.dll** beside it. Both editions use the same web profile on the same Windows account.

The app targets Windows 11 x64. It needs an internet connection and the [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). The binaries are unsigned.

### Window controls

Right-click the dark green tray icon or press **Alt+Space** and choose **Discord Mint options**. Turn on **Close to tray** to keep Discord Mint running when you close its window. This setting is off by default.

| Shortcut | Action |
| --- | --- |
| Ctrl+R or F5 | Reload Discord |
| Alt+Left or Alt+Right | Move back or forward |
| Ctrl+Plus or Ctrl+Minus | Zoom in or out |
| Ctrl+0 | Reset zoom |
| F11 | Toggle full screen |
| Ctrl+Q | Quit from the main window or close the active pop-out |

### What runs on your PC

Rust handles the window, tray menu, keyboard shortcuts, installer and uninstaller. WebView2 runs Discord’s web interface. Discord manages sign-in, messages and calls. Camera, microphone and screen sharing depend on browser support, device permissions and Discord. Desktop game overlays and global hotkeys are outside this build.

There is no separate token form, injected JavaScript or app analytics service. User-clicked external web links open in your default browser. The WebView2 profile stores local session data and cache. Keep it private.

| Location | Purpose |
| --- | --- |
| `%LOCALAPPDATA%\Programs\DiscordMint` | Installed app and uninstaller |
| `%LOCALAPPDATA%\DiscordMint\WebView2` | Local Discord Web profile |

To remove the installed edition, quit from the tray, then open **Settings → Apps → Installed apps → Discord Mint → Uninstall**. You can optionally clear the local session. A temporary copy of the uninstaller can remain in the Windows temporary folder. Removing the portable folder alone leaves the profile intact.

## Startup timing

Windows starts WebView2 from Rust before drawing the window. Android starts loading the page before finishing the toolbar and reuses its WebView across rotation and typical launcher re-entry. Both preserve the browser cache and session on the device.

Select **About Discord Mint** from the Windows tray or Android **⋮** menu. The timer runs from app initialization to the first Discord page load reported by the browser, which can be the sign-in screen. It excludes process creation and does not measure when chat is interactive. The result stays on the device. Test a fresh launch and a repeat launch separately. WebView startup, network speed and Discord’s servers affect the results.

## Build for Android

On x86-64 Linux, install JDK 21, zip, Rust, Android SDK platform 36, Build Tools 36.0.0 and NDK r27d. Set `ANDROID_SDK_ROOT` and `ANDROID_NDK_HOME` to your local installations.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cd android
./build.sh
```

The script runs six Rust tests and eleven JNI checks, then creates an unsigned aligned APK under `android/build`. To sign your own build, set `MINT_KEYSTORE` to an absolute path to a PKCS12 keystore with alias `mint` and `MINT_PASSWORD_FILE` to the absolute path of its password file before running the script. Keep both outside the repo. Android requires the same signing key for in-place updates.

## Build the Windows release

The release uses Rust 1.93.0 and the x64 GNU Windows toolchain. Install MinGW-w64 with its resource compiler. On a Linux host the build expects `x86_64-w64-mingw32-gcc` and `x86_64-w64-mingw32-windres` on PATH. On Windows, set `WINDRES` if the executable is named differently from `windres`.

Run the commands in order. The installer embeds the compiled app from the same output directory.

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked --lib
cargo build --locked --release --target x86_64-pc-windows-gnu --bin DiscordMint
cargo build --locked --release --target x86_64-pc-windows-gnu --no-default-features --features installer --bin DiscordMintSetup
```

Outputs are in `target/x86_64-pc-windows-gnu/release`. For a standalone launch, copy `vendor/WebView2Loader.dll` beside the application. Setup includes it automatically.

The nine unit tests cover link handling, zoom, installation, upgrades, rollback and file preservation. The Windows UI, sign-in and media features still need live Windows testing. Startup time and total memory across the app and WebView2 processes have not been benchmarked.

## Credits

The WebView2 loader comes from Microsoft.Web.WebView2 1.0.3800.47. See the [Windows notices](THIRD-PARTY.txt) and [Android notices](android/assets/THIRD-PARTY.txt). Discord and its logo belong to Discord Inc. The green icon distinguishes this community build.
