// Publish a complete new installation at once. Only replace a folder whose
// marker matches, and never walk an existing tree to remove unknown files.
use std::{
    fs,
    io::{self, ErrorKind},
    path::Path,
};
pub const MARK: &str = ".discord-mint";
const OWNER: &[u8] = b"Discord Mint / 1\n";
pub fn owned(dir: &Path) -> bool {
    fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && !m.is_symlink())
        && fs::read(dir.join(MARK)).is_ok_and(|bytes| bytes == OWNER)
}
fn known_name(s: &str) -> bool {
    !s.is_empty() && !s.contains(['/', '\\', ':']) && s != ".." && s != "." && s != MARK
}
fn remove_one(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        x => x,
    }
}
pub fn remove_files(dir: &Path, names: &[&str]) -> io::Result<()> {
    if !owned(dir) || names.iter().any(|s| !known_name(s)) {
        return Err(io::Error::other(
            "This folder is not a Discord Mint installation.",
        ));
    }
    for name in names {
        remove_one(&dir.join(name))?;
    }
    remove_one(&dir.join(MARK))?;
    match fs::remove_dir(dir) {
        Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => Ok(()),
        other => other,
    }
}
pub fn publish(
    dir: &Path,
    files: &[(&str, &[u8])],
    finish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let parent = dir
        .parent()
        .ok_or_else(|| io::Error::other("The installation folder has no parent."))?;
    fs::create_dir_all(parent)?;
    let names: Vec<_> = files.iter().map(|p| p.0).collect();
    if names.iter().any(|s| !known_name(s)) {
        return Err(io::Error::other("Invalid package name."));
    }
    let upgrade = dir.try_exists()?;
    if upgrade {
        if !owned(dir) {
            return Err(io::Error::other(
                "The target folder already exists and is not owned by Discord Mint.",
            ));
        }
        for e in fs::read_dir(dir)? {
            let entry = e?;
            let name = entry.file_name();
            if !entry.file_type()?.is_file() || (name != MARK && !names.iter().any(|n| name == *n))
            {
                return Err(io::Error::other("Extra files were found in the application directory. Move those files out before reinstalling."));
            }
        }
    }
    let stage = parent.join(format!(".discord-mint-stage-{}", std::process::id()));
    let old = parent.join(format!(".discord-mint-backup-{}", std::process::id()));
    if old.try_exists()? {
        return Err(io::Error::other("A previous setup backup needs attention."));
    }
    fs::create_dir(&stage)?;
    let write = (|| {
        fs::write(stage.join(MARK), OWNER)?;
        for (name, bytes) in files {
            fs::write(stage.join(name), bytes)?;
        }
        if upgrade {
            fs::rename(dir, &old)?;
        }
        if let Err(e) = fs::rename(&stage, dir) {
            if upgrade {
                fs::rename(&old, dir)?;
            }
            return Err(e);
        }
        if let Err(e) = finish() {
            fs::rename(dir, &stage)?;
            if upgrade {
                fs::rename(&old, dir)?;
            }
            return Err(e);
        }
        Ok(())
    })();
    if write.is_err() {
        let _ = remove_files(&stage, &names);
    } else if upgrade {
        remove_files(&old, &names)?;
    }
    write
}
#[cfg(test)]
mod tests {
    use super::*;
    fn root(test: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "discord-mint-test-{test}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    #[test]
    fn install_upgrade_remove() {
        let parent = root("roundtrip");
        let dir = parent.join("Discord Mint");
        for version in ["v1", "v2"] {
            publish(
                &dir,
                &[
                    ("DiscordMint.exe", version.as_bytes()),
                    ("Loader.dll", b"loader"),
                ],
                || Ok(()),
            )
            .unwrap();
            assert_eq!(
                fs::read(dir.join("DiscordMint.exe")).unwrap(),
                version.as_bytes()
            );
        }
        remove_files(&dir, &["DiscordMint.exe", "Loader.dll"]).unwrap();
        fs::remove_dir(parent).unwrap();
    }
    #[test]
    fn refuses_unowned_folder() {
        let parent = root("foreign");
        let dir = parent.join("Discord Mint");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("DiscordMint.exe"), b"original").unwrap();
        assert!(publish(&dir, &[("DiscordMint.exe", b"new")], || Ok(())).is_err());
        assert!(remove_files(&dir, &["DiscordMint.exe"]).is_err());
        assert_eq!(fs::read(dir.join("DiscordMint.exe")).unwrap(), b"original");
        fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn rollback_on_failure() {
        let parent = root("rollback");
        let dir = parent.join("Discord Mint");
        publish(&dir, &[("DiscordMint.exe", b"old")], || Ok(())).unwrap();
        assert!(publish(&dir, &[("DiscordMint.exe", b"new")], || Err(
            io::Error::other("test failure")
        ))
        .is_err());
        assert_eq!(fs::read(dir.join("DiscordMint.exe")).unwrap(), b"old");
        fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn preserve_unrelated_files() {
        let parent = root("preserve");
        let dir = parent.join("Discord Mint");
        publish(&dir, &[("DiscordMint.exe", b"bin")], || Ok(())).unwrap();
        fs::write(dir.join("mine.txt"), b"mine").unwrap();
        assert!(publish(&dir, &[("DiscordMint.exe", b"new")], || Ok(())).is_err());
        remove_files(&dir, &["DiscordMint.exe"]).unwrap();
        assert_eq!(fs::read(dir.join("mine.txt")).unwrap(), b"mine");
        fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn reject_traversal() {
        let parent = root("check");
        let dir = parent.join("Discord Mint");
        assert!(publish(&dir, &[("../bad", b"bad")], || Ok(())).is_err());
        assert!(!parent.join("bad").exists());
        fs::remove_dir(parent).unwrap();
    }
}
