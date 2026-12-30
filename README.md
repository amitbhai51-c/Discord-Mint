<p align="center">
  <img src="assets/discord-mint.png" width="104" height="104" alt="Discord Mint icon">
</p>

<h1 align="center">Discord Mint</h1>

<p align="center">
  Discord Web in a dedicated Windows window, with a Rust desktop app and installer.
</p>

<p align="center">
  <a href="https://github.com/amitbhai51-c/Discord-Mint/releases/latest/download/DiscordMintSetup.exe"><b>Download for Windows x64</b></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/amitbhai51-c/Discord-Mint/releases/latest">Releases and portable builds</a>
</p>

Discord Mint is an **unofficial** desktop app. It opens [Discord Web](https://discord.com/app) in Microsoft Edge WebView2. Sign in with your usual Discord account to access your chats, friends and servers.

**No Nitro subscription is required to use Discord Mint.** Discord still controls access to paid features. The app is independent of Discord Inc.

## Get started

1. Download **DiscordMintSetup.exe** from [Releases](https://github.com/amitbhai51-c/Discord-Mint/releases/latest).
2. Choose **Install Discord Mint**. Setup adds a Start menu entry and an optional desktop shortcut for your Windows account.
3. Click **Open Discord Mint** and sign in on Discord’s page.

For the portable edition, extract the entire ZIP and run **DiscordMint.exe**. Keep **WebView2Loader.dll** beside it. Both editions use the same web profile on the same Windows account.

The app targets Windows 11 x64. It needs an internet connection and the [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download). The binaries are unsigned.

## Window controls

Right-click the dark green tray icon or press **Alt+Space** and choose **Discord Mint options**. Turn on **Close to tray** to keep Discord Mint running when you close its window. This setting is off by default.

| Shortcut | Action |
| --- | --- |
| Ctrl+R or F5 | Reload Discord |
| Alt+Left or Alt+Right | Move back or forward |
| Ctrl+Plus or Ctrl+Minus | Zoom in or out |
| Ctrl+0 | Reset zoom |
| F11 | Toggle full screen |
| Ctrl+Q | Quit from the main window or close the active pop-out |

## What runs on your PC

Rust handles the window, tray menu, keyboard shortcuts, installer and uninstaller. WebView2 runs Discord’s web interface. Discord manages sign-in, messages and calls. Camera, microphone and screen sharing depend on browser support, device permissions and Discord. Desktop game overlays and global hotkeys are outside this build.

There is no separate token form, injected JavaScript or app analytics service. User-clicked external web links open in your default browser. The WebView2 profile stores local session data and cache. Keep it private.

| Location | Purpose |
| --- | --- |
| `%LOCALAPPDATA%\Programs\DiscordMint` | Installed app and uninstaller |
| `%LOCALAPPDATA%\DiscordMint\WebView2` | Local Discord Web profile |

To remove the installed edition, quit from the tray, then open **Settings → Apps → Installed apps → Discord Mint → Uninstall**. You can optionally clear the local session. A temporary copy of the uninstaller can remain in the Windows temporary folder. Removing the portable folder alone leaves the profile intact.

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

The WebView2 loader comes from Microsoft.Web.WebView2 1.0.3800.47. See [third-party notices](THIRD-PARTY.txt). Discord and its logo belong to Discord Inc. The green icon distinguishes this community build.
