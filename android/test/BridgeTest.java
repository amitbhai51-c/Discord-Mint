package io.github.amitbhai51c.discordmint;
public class BridgeTest {
    public static void main(String[] args) {
        assert Mint.home().equals("https://discord.com/app");
        assert Mint.route("https://discord.com/login") == Mint.INSIDE;
        assert Mint.route("https://discord.com:443/channels/@me") == Mint.INSIDE;
        assert Mint.route("https://discord.com.attacker.invalid/") == Mint.BROWSER;
        assert Mint.route("file:///sdcard/") == Mint.BLOCK;
        assert Mint.route("https://discord.com@invalid.org") == Mint.BLOCK;
        assert Mint.route("intent://link") == Mint.BLOCK;
        assert Mint.pageWidth(390,0)==920;
        assert Mint.userAgent("Mobile Chrome/123.4",true).contains("Chrome/123.4");
        assert Mint.canPrompt("https://discord.com/",Mint.home());
        assert !Mint.canPrompt("https://example.org",Mint.home());
        System.out.println("All 11 JNI checks passed.");
    }
}
