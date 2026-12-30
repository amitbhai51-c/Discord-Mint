use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!(
        "cargo:rustc-env=MINT_PAYLOAD={}",
        dir.ancestors()
            .nth(3)
            .unwrap()
            .join("DiscordMint.exe")
            .display()
    );
    fs::copy("assets/discord-mint.ico", dir.join("discord-mint.ico")).unwrap();
    fs::copy("assets/app.manifest", dir.join("app.manifest")).unwrap();
    for (bin, desc) in [
        ("DiscordMint", "Discord Mint"),
        ("DiscordMintSetup", "Discord Mint Setup"),
    ] {
        let rc = format!(
            r#"1 ICON "discord-mint.ico"
1 24 "app.manifest"
1 VERSIONINFO
FILEVERSION 1,2,0,0
PRODUCTVERSION 1,2,0,0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "{desc}"
      VALUE "FileVersion", "1.2.0"
      VALUE "OriginalFilename", "{bin}.exe"
      VALUE "ProductName", "Discord Mint"
      VALUE "ProductVersion", "1.2.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END"#
        );
        fs::write(dir.join("mint.rc"), rc).unwrap();
        let is_msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
        let output = format!("{bin}.{}", if is_msvc { "res" } else { "o" });
        let status = if is_msvc {
            println!("cargo:rustc-link-arg-bin={bin}=/MANIFEST:NO");
            Command::new("rc.exe")
                .current_dir(&dir)
                .args(["/nologo", "/fo", &output, "mint.rc"])
                .status()
        } else {
            let compiler = env::var("WINDRES").unwrap_or_else(|_| {
                if cfg!(windows) {
                    "windres"
                } else {
                    "x86_64-w64-mingw32-windres"
                }
                .into()
            });
            Command::new(compiler)
                .current_dir(&dir)
                .args(["-i", "mint.rc", "-O", "coff", "-o", &output])
                .status()
        };
        assert!(status.expect("Windows resource compiler missing").success());
        println!(
            "cargo:rustc-link-arg-bin={bin}={}",
            dir.join(output).display()
        );
    }
}
