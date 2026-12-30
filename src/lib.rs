#[cfg(windows)]
pub mod win;
pub const HOME: &str = "https://discord.com/app";
pub const RUNTIME_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/#download";
pub const PRODUCT: &str = "Discord Mint";
pub const CLASS: &str = "DiscordMint.Main.1";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(PartialEq, Eq, Debug)]
pub enum Route {
    Discord,
    Browser,
    Block,
}
// Input is an absolute URL serialized by WebView2. Nothing from web content
// may be passed to the OS as a local file, command, or custom URI scheme.
pub fn route(uri: &str) -> Route {
    if uri
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '<' | '>'))
    {
        return Route::Block;
    }
    let Some((scheme, rest)) = uri.split_once("://") else {
        return Route::Block;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains(['@', '%']) || !matches!(scheme, "https" | "http") {
        return Route::Block;
    }
    if scheme == "https"
        && (host.eq_ignore_ascii_case("discord.com")
            || host.eq_ignore_ascii_case("discord.com:443"))
    {
        Route::Discord
    } else {
        Route::Browser
    }
}
pub fn zoom(current: f64, steps: i32) -> f64 {
    if steps == 0 {
        1.0
    } else {
        ((current * 10.).round() + steps as f64).clamp(5., 25.) / 10.
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discord_origin() {
        for u in [
            HOME,
            "https://discord.com",
            "https://discord.com/channels/@me",
            "https://DISCORD.COM:443/login?redirect_to=%2Fapp",
            "https://discord.com/invite/test",
        ] {
            assert_eq!(route(u), Route::Discord);
        }
    }
    #[test]
    fn browser() {
        for u in [
            "https://discord.com.example.org",
            "http://discord.com/login",
            "https://discord.com:80/",
            "https://support.discord.com/",
            "https://cdn.discordapp.com/attachments/1",
            "https://example.org/?redirect=https://discord.com",
        ] {
            assert_eq!(route(u), Route::Browser);
        }
    }
    #[test]
    fn blocked() {
        for u in [
            "",
            "blob:https://discord.com/example",
            "about:blank",
            "file:///C:/cmd.exe",
            "data:text/plain,x",
            "javascript:alert(1)",
            "discord://foo",
            "https://discord.com@evil.org",
            "https://%64iscord.com",
            "https:///evil",
            "https://discord.com\\@evil",
            "https://example.org/\nfoo",
            "http://x/\"",
            "https://example.org/\0",
        ] {
            assert_eq!(route(u), Route::Block, "{u:?}");
        }
    }
    #[test]
    fn zoom_limits() {
        assert_eq!(zoom(1., 1), 1.1);
        assert_eq!(zoom(0.5, -1), 0.5);
        assert_eq!(zoom(2.5, 1), 2.5);
        assert_eq!(zoom(1.6, 0), 1.);
    }
}
pub mod install;
