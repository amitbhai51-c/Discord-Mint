package io.github.amitbhai51c.discordmint;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.webkit.*;
import android.widget.*;
import java.util.ArrayList;

public final class MainActivity extends Activity {
    private static final int FILES = 10, MEDIA = 11;
    private static final int WIDE = -1, WRAP = -2;
    private static final int CANVAS = 0xff0b1915, MINT = 0xff75edbd;
    private FrameLayout root;
    private LinearLayout main;
    private WebView web;
    private ProgressBar progress;
    private LinearLayout failure;
    private View video;
    private WebChromeClient.CustomViewCallback closeVideo;
    private SharedPreferences prefs;
    private ValueCallback<Uri[]> picker;
    private PermissionRequest media;
    private AlertDialog consent;
    private String agent;
    private int mode;
    private long start, firstPage = -1;
    private boolean failed, picking, requesting;

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }
    private TextView label(String text, int size, int color) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextSize(size);
        view.setTextColor(color);
        view.setGravity(Gravity.CENTER_VERTICAL);
        return view;
    }
    @Override public void onCreate(Bundle state) {
        start = SystemClock.elapsedRealtime();
        super.onCreate(state);
        prefs = getSharedPreferences("view", MODE_PRIVATE);
        mode = prefs.getInt("mode", 0);
        root = new FrameLayout(this);
        root.setBackgroundColor(CANVAS);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((v, insets) -> {
                android.graphics.Insets bars = insets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        main = new LinearLayout(this);
        main.setOrientation(LinearLayout.VERTICAL);
        root.addView(main, WIDE, WIDE);
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        }
        try {
            web = new WebView(this);
        } catch (RuntimeException unavailable) {
            TextView info = label("Android System WebView is unavailable. Enable or update it, then reopen Discord Mint.", 17, MINT);
            info.setPadding(dp(24), dp(24), dp(24), dp(24));
            main.addView(info, WIDE, WIDE);
            return;
        }
        web.setBackgroundColor(CANVAS);
        WebSettings settings = web.getSettings();
        agent = settings.getUserAgentString();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setGeolocationEnabled(false);
        settings.setCacheMode(WebSettings.LOAD_DEFAULT);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setSupportMultipleWindows(false);
        web.setWebViewClient(new Pages());
        web.setWebChromeClient(new Chrome());
        fit();
        // Submit the first request before inflating nonessential controls.
        // The activity and WebView survive rotation and launcher re-entry.
        web.loadUrl(Mint.home());
        LinearLayout bar = new LinearLayout(this);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setPadding(dp(14), 0, 0, 0);
        ImageView mark = new ImageView(this);
        mark.setImageResource(R.drawable.mark);
        bar.addView(mark, dp(30), dp(30));
        TextView title = label("Discord Mint", 17, 0xffeffff8);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        title.setPadding(dp(10), 0, 0, 0);
        bar.addView(title, new LinearLayout.LayoutParams(0, WIDE, 1));
        TextView menu = label("⋮", 25, MINT);
        menu.setGravity(Gravity.CENTER);
        menu.setContentDescription("Discord Mint options");
        menu.setOnClickListener(this::options);
        bar.addView(menu, dp(52), dp(48));
        main.addView(bar, WIDE, dp(48));
        progress = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        progress.setMax(100);
        main.addView(progress, WIDE, dp(3));
        FrameLayout stage = new FrameLayout(this);
        main.addView(stage, new LinearLayout.LayoutParams(WIDE, 0, 1));
        stage.addView(web, WIDE, WIDE);
        failure = new LinearLayout(this);
        failure.setOrientation(LinearLayout.VERTICAL);
        failure.setBackgroundColor(CANVAS);
        failure.setGravity(Gravity.CENTER);
        failure.addView(label("Couldn’t load Discord", 21, 0xffeffff8));
        TextView help = label("Check your connection and try again.", 15, 0xffb1cfc3);
        help.setPadding(0, dp(8), 0, dp(20));
        failure.addView(help);
        Button retry = new Button(this);
        retry.setText("Try again");
        retry.setOnClickListener(v -> web.loadUrl(Mint.home()));
        failure.addView(retry, WRAP, WRAP);
        stage.addView(failure, WIDE, WIDE);
        failure.setVisibility(failed ? View.VISIBLE : View.GONE);
    }

    private void fit() {
        int width = getResources().getConfiguration().screenWidthDp;
        web.setInitialScale(Math.round(dp(width) * 100f / Mint.pageWidth(width, mode)));
        web.getSettings().setUserAgentString(Mint.userAgent(agent, mode != 2));
    }

    private void options(View anchor) {
        PopupMenu menu = new PopupMenu(this, anchor);
        menu.getMenu().add(0, 1, 0, "Discord home");
        menu.getMenu().add(0, 2, 1, "Reload");
        menu.getMenu().add(0, 3, 2, "Page view");
        menu.getMenu().add(0, 4, 3, "Open in browser");
        menu.getMenu().add(0, 5, 4, "About Discord Mint");
        menu.setOnMenuItemClickListener(item -> {
            switch (item.getItemId()) {
                case 1: web.loadUrl(Mint.home()); break;
                case 2: if (failed) web.loadUrl(Mint.home()); else web.reload(); break;
                case 3:
                    String[] choices = {"Desktop · fit to screen", "Desktop · larger text", "Phone view"};
                    new AlertDialog.Builder(this).setTitle("Page view")
                        .setSingleChoiceItems(choices, mode, (dialog, value) -> {
                            dialog.dismiss();
                            if (value == mode) return;
                            mode = value;
                            prefs.edit().putInt("mode", mode).apply();
                            fit();
                            web.reload();
                        }).show();
                    break;
                case 4: external(Uri.parse(Mint.home())); break;
                case 5:
                    String time = firstPage < 0 ? "Pending" : firstPage + " ms";
                    new AlertDialog.Builder(this).setTitle("Discord Mint 1.2.0")
                        .setMessage("Unofficial host for discord.com using Rust and Android System WebView.\n\nLaunch to first page load   •   " + time
                            + "\nChat may take longer to connect.\n\nPinch to zoom. Use landscape for more room.")
                        .setPositiveButton("OK", null).show();
                    break;
                default: return false;
            }
            return true;
        });
        menu.show();
    }
    private void external(Uri uri) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException | SecurityException e) {
            Toast.makeText(this, "Cannot open this link", Toast.LENGTH_SHORT).show();
        }
    }
    private String current() {
        String url = web.getUrl();
        return url == null ? "" : url;
    }
    private final class Pages extends WebViewClient {
        @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest req) {
            Uri url = req.getUrl();
            if (!req.isForMainFrame()) return !"https".equals(url.getScheme()) && !"about".equals(url.getScheme());
            int action = Mint.route(url.toString());
            if (action == Mint.BROWSER && req.hasGesture()) external(url);
            return action != Mint.INSIDE;
        }
        @Override public void onPageStarted(WebView view, String url, Bitmap icon) {
            cancelRequests();
            failed = Mint.route(url) != Mint.INSIDE;
            if (failed) view.stopLoading();
            if (failure != null) failure.setVisibility(failed ? View.VISIBLE : View.GONE);
        }
        @Override public void onReceivedError(WebView view, WebResourceRequest req, WebResourceError error) {
            if (req.isForMainFrame()) showError();
        }
        @Override public void onReceivedHttpError(WebView view, WebResourceRequest req, WebResourceResponse res) {
            if (req.isForMainFrame() && res.getStatusCode() >= 500) showError();
        }
        private void showError() {
            failed = true;
            if (failure != null) failure.setVisibility(View.VISIBLE);
        }
        @Override public void onPageFinished(WebView view, String url) {
            if (!failed && firstPage < 0 && Mint.route(url) == Mint.INSIDE && url.equals(current())) {
                firstPage = SystemClock.elapsedRealtime() - start;
            }
        }
    }
    private final class Chrome extends WebChromeClient {
        @Override public void onProgressChanged(WebView view, int percent) {
            if (progress == null) return;
            progress.setProgress(percent);
            progress.setVisibility(percent < 100 ? View.VISIBLE : View.INVISIBLE);
        }
        @Override public void onShowCustomView(View v, CustomViewCallback cb) {
            if (video != null) { cb.onCustomViewHidden(); return; }
            video = v;
            closeVideo = cb;
            root.addView(video, WIDE, WIDE);
            main.setVisibility(View.GONE);
        }
        @Override public void onHideCustomView() { endVideo(); }
        @Override public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> cb, FileChooserParams params) {
            if (picking || Mint.route(current()) != Mint.INSIDE) { cb.onReceiveValue(null); return true; }
            Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
            picker = cb;
            picking = true;
            try { startActivityForResult(pick, FILES); }
            catch (ActivityNotFoundException | SecurityException e) {
                picker = null;
                picking = false;
                cb.onReceiveValue(null);
            }
            return true;
        }
        @Override public void onPermissionRequest(PermissionRequest request) {
            if (media != null || requesting || !Mint.canPrompt(request.getOrigin().toString(), current())) {
                request.deny();
                return;
            }
            ArrayList<String> wanted = new ArrayList<>();
            for (String feature : request.getResources()) {
                if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(feature)) wanted.add(Manifest.permission.RECORD_AUDIO);
                else if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(feature)) wanted.add(Manifest.permission.CAMERA);
                else { request.deny(); return; }
            }
            if (wanted.isEmpty()) { request.deny(); return; }
            media = request;
            String what = wanted.size() == 2 ? "camera and microphone" :
                (wanted.contains(Manifest.permission.CAMERA) ? "camera" : "microphone");
            consent = new AlertDialog.Builder(MainActivity.this)
                .setMessage("Allow discord.com to use your " + what + " for this request?")
                .setNegativeButton("Deny", (d, i) -> finishMedia(false))
                .setOnCancelListener(d -> finishMedia(false))
                .setPositiveButton("Allow", (d, i) -> {
                    if (media != request) return;
                    wanted.removeIf(p -> checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED);
                    if (wanted.isEmpty()) finishMedia(true);
                    else {
                        requesting = true;
                        requestPermissions(wanted.toArray(new String[0]), MEDIA);
                    }
                }).show();
        }
        @Override public void onPermissionRequestCanceled(PermissionRequest request) {
            if (media == request) {
                media = null;
                if (consent != null) consent.dismiss();
                consent = null;
            }
        }
    }
    @Override protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code != FILES) return;
        picking = false;
        ValueCallback<Uri[]> cb = picker;
        picker = null;
        if (cb == null) return;
        ArrayList<Uri> selected = new ArrayList<>();
        if (result == RESULT_OK && data != null && Mint.route(current()) == Mint.INSIDE) {
            if (data.getClipData() != null) {
                for (int i = 0; i < data.getClipData().getItemCount(); i++)
                    selected.add(data.getClipData().getItemAt(i).getUri());
            } else selected.add(data.getData());
        }
        selected.removeIf(u -> u == null || !"content".equals(u.getScheme()));
        cb.onReceiveValue(selected.isEmpty() ? null : selected.toArray(new Uri[0]));
    }
    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code != MEDIA) return;
        requesting = false;
        boolean ok = results.length > 0;
        for (int result : results) ok &= result == PackageManager.PERMISSION_GRANTED;
        finishMedia(ok);
    }
    private void finishMedia(boolean allow) {
        PermissionRequest r = media;
        media = null;
        if (consent != null) consent.dismiss();
        consent = null;
        if (r == null) return;
        if (allow && Mint.canPrompt(r.getOrigin().toString(), current())) r.grant(r.getResources());
        else r.deny();
    }
    private void cancelRequests() {
        finishMedia(false);
        if (picker != null) {
            ValueCallback<Uri[]> cb = picker;
            picker = null;
            cb.onReceiveValue(null);
        }
    }
    private void endVideo() {
        if (video == null) return;
        root.removeView(video);
        video = null;
        main.setVisibility(View.VISIBLE);
        closeVideo.onCustomViewHidden();
    }
    private void back() {
        if (video != null) endVideo();
        else if (web != null && web.canGoBack()) web.goBack();
        else moveTaskToBack(true);
    }
    @Override public void onBackPressed() { back(); }
    @Override protected void onPause() {
        if (web != null) web.onPause();
        super.onPause();
    }
    @Override protected void onResume() {
        super.onResume();
        if (web != null) web.onResume();
    }
    @Override protected void onDestroy() {
        cancelRequests();
        endVideo();
        if (web != null) {
            ((ViewGroup) web.getParent()).removeView(web);
            web.destroy();
        }
        super.onDestroy();
    }
}
