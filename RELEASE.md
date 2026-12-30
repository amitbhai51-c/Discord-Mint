## Discord Mint v1.2.0

Android and Windows now share a rounded dark green icon. Use your existing Discord account, chats and servers through Discord Web.

### Pick your download

- **DiscordMint-1.2.0.apk** — Signed Android package for Android 8.0 or later. Includes ARM64, ARMv7, x86 and x86-64. Use an up-to-date Android System WebView. Open **⋮ → Page view** to switch between desktop and phone layouts.
- **DiscordMintSetup.exe** — Windows x64 installer. Quit any running copy of Discord Mint before updating.
- **DiscordMint-1.2.0-Windows-x64-Portable.zip** — Extract the entire ZIP, then run **DiscordMint.exe**.
- **SHA256SUMS.txt** — Checksums for all three downloads.

### Startup changes

The Windows Rust app starts WebView2 while building the window. Android begins loading Discord before finishing the toolbar and keeps the same page open across rotation and launcher re-entry. Both use the browser cache.

Choose **About Discord Mint** from the Windows tray menu or the Android **⋮** menu to see the time to the first page load. Chat can take longer to connect. Speed depends on your device, network and Discord.

### Compatibility

Discord Mint is an unofficial host for Discord Web. Discord controls sign-in, browser support and paid features. Windows requires Microsoft Edge WebView2. The Windows executables are unsigned.

The Rust and JNI tests passed. The APK signature, native libraries and Windows installer contents were checked. Live sign-in, calls and startup speed still need testing on devices.
