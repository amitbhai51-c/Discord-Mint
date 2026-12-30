package io.github.amitbhai51c.discordmint;

final class Mint {
    static { System.loadLibrary("mint"); }
    static final int BLOCK = 0, INSIDE = 1, BROWSER = 2;
    static native String home();
    static native int route(String url);
    static native String userAgent(String original, boolean desktop);
    static native int pageWidth(int widthDp, int mode);
    static native boolean canPrompt(String origin, String current);
    private Mint() {}
}
