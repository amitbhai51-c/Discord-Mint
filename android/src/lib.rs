// Shared application rules. Android views and runtime permissions are handled on the UI thread.
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jint, jstring},
    JNIEnv,
};
const HOME: &str = "https://discord.com/app";
const BLOCK: i32 = 0;
const INSIDE: i32 = 1;
const BROWSER: i32 = 2;

fn route(uri: &str) -> i32 {
    if uri
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '<' | '>'))
    {
        return BLOCK;
    }
    let Some((scheme, other)) = uri.split_once("://") else {
        return BLOCK;
    };
    let host = other.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains(['@', '%']) || !matches!(scheme, "https" | "http") {
        return BLOCK;
    }
    if scheme == "https"
        && (host.eq_ignore_ascii_case("discord.com")
            || host.eq_ignore_ascii_case("discord.com:443"))
    {
        INSIDE
    } else {
        BROWSER
    }
}

fn desktop_agent(original: &str, desktop: bool) -> String {
    if !desktop {
        return original.to_owned();
    }
    // Use the actual browser build number, including after a System WebView update.
    let Some(v) = original
        .split_ascii_whitespace()
        .find_map(|s| s.strip_prefix("Chrome/"))
    else {
        return original.to_owned();
    };
    if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return original.to_owned();
    }
    format!("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{v} Safari/537.36")
}
fn width(dp: i32, mode: i32) -> i32 {
    // The desktop page needs room for both the channel list and the chat.
    match mode {
        0 => dp.max(920),
        1 => dp.max(720),
        _ => dp.max(1),
    }
}
fn permission(origin: &str, current: &str) -> bool {
    route(origin) == INSIDE
        && route(current) == INSIDE
        && origin.trim_end_matches('/').split('/').count() == 3
        && !origin.contains(['#', '?'])
}
fn string(env: &mut JNIEnv, v: &JString) -> String {
    env.get_string(v).map(Into::into).unwrap_or_default()
}
fn java(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
#[no_mangle]
pub extern "system" fn Java_io_github_amitbhai51c_discordmint_Mint_home(
    mut e: JNIEnv,
    _: JClass,
) -> jstring {
    java(&mut e, HOME)
}
#[no_mangle]
pub extern "system" fn Java_io_github_amitbhai51c_discordmint_Mint_route(
    mut e: JNIEnv,
    _: JClass,
    u: JString,
) -> jint {
    route(&string(&mut e, &u))
}
#[no_mangle]
pub extern "system" fn Java_io_github_amitbhai51c_discordmint_Mint_userAgent(
    mut e: JNIEnv,
    _: JClass,
    u: JString,
    d: jboolean,
) -> jstring {
    let ua = desktop_agent(&string(&mut e, &u), d != 0);
    java(&mut e, &ua)
}
#[no_mangle]
pub extern "system" fn Java_io_github_amitbhai51c_discordmint_Mint_pageWidth(
    _: JNIEnv,
    _: JClass,
    w: jint,
    m: jint,
) -> jint {
    width(w, m)
}
#[no_mangle]
pub extern "system" fn Java_io_github_amitbhai51c_discordmint_Mint_canPrompt(
    mut e: JNIEnv,
    _: JClass,
    o: JString,
    c: JString,
) -> jboolean {
    permission(&string(&mut e, &o), &string(&mut e, &c)) as jboolean
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn client() {
        for u in [
            HOME,
            "https://discord.com/",
            "https://discord.com:443/channels/@me",
            "https://DISCORD.com/login?next=%2Fapp",
        ] {
            assert_eq!(route(u), INSIDE);
        }
    }
    #[test]
    fn other_sites() {
        for u in [
            "https://cdn.discordapp.com/foo",
            "https://discord.com.evil.org",
            "https://support.discord.com",
            "http://discord.com",
            "https://discord.com:8080",
        ] {
            assert_eq!(route(u), BROWSER);
        }
    }
    #[test]
    fn restricted() {
        for u in [
            "",
            "intent://link",
            "discord://",
            "content://image",
            "javascript:alert(1)",
            "file:///foo",
            "https://discord.com@evil.test",
            "https://discord.com\\evil",
            "https://%64iscord.com/",
            "https://discord.com\n/",
        ] {
            assert_eq!(route(u), BLOCK);
        }
    }
    #[test]
    fn media() {
        assert!(permission("https://discord.com/", HOME));
        assert!(!permission("http://discord.com", HOME));
        assert!(!permission("https://discord.com/a", HOME));
        assert!(!permission("https://discord.com", "https://example.org/"));
        assert!(!permission("https://discord.com.invalid", HOME));
    }
    #[test]
    fn ua() {
        let ua = "Mozilla Mobile Chrome/132.3.1.2 Mobile Safari/537.36";
        assert_eq!(desktop_agent(ua, false), ua);
        let other = desktop_agent(ua, true);
        assert!(!other.contains("Mobile"));
        assert!(other.contains("Chrome/132.3.1.2"));
        assert_eq!(desktop_agent("unknown", true), "unknown");
    }
    #[test]
    fn sizes() {
        assert_eq!(width(390, 0), 920);
        assert_eq!(width(400, 1), 720);
        assert_eq!(width(1280, 0), 1280);
        assert_eq!(width(0, 2), 1);
    }
}
