package com.minquankun.todoapp;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.ProgressBar;
import android.widget.Toast;
import android.window.OnBackInvokedDispatcher;

public final class MainActivity extends Activity {
    private static final Uri HOME = Uri.parse("https://todoapp-rust.minquan-kun.workers.dev/");
    private WebView web;
    private View error;
    private ProgressBar progress;

    private static boolean isApp(Uri url) {
        return "https".equals(url.getScheme()) && HOME.getEncodedAuthority().equals(url.getEncodedAuthority());
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        setContentView(R.layout.main);
        web = findViewById(R.id.web);
        error = findViewById(R.id.error);
        progress = findViewById(R.id.progress);
        findViewById(R.id.retry).setOnClickListener(v -> loadHome());

        if (Build.VERSION.SDK_INT >= 35) {
            View content = findViewById(android.R.id.content);
            content.setOnApplyWindowInsetsListener((view, window) -> {
                Insets safe = window.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                view.setPadding(safe.left, safe.top, safe.right, safe.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }

        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setUserAgentString(settings.getUserAgentString() + " MikuTodoAndroid");
        CookieManager.getInstance().setAcceptThirdPartyCookies(web, false);
        web.setWebChromeClient(new WebChromeClient() {
            @Override public void onProgressChanged(WebView view, int value) {
                progress.setProgress(value);
                progress.setVisibility(value < 100 && web.isShown() ? View.VISIBLE : View.GONE);
            }
        });
        web.setWebViewClient(new WebViewClient() {
            @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri url = request.getUrl();
                if (isApp(url)) return false;
                if (request.isForMainFrame() && request.hasGesture() && "https".equals(url.getScheme())) {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, url).addCategory(Intent.CATEGORY_BROWSABLE));
                    } catch (ActivityNotFoundException e) {
                        Toast.makeText(view.getContext(), "Không tìm thấy trình duyệt.", Toast.LENGTH_SHORT).show();
                    }
                }
                return true;
            }

            @Override public void onPageStarted(WebView view, String url, Bitmap icon) {
                if (!isApp(Uri.parse(url))) {
                    view.stopLoading();
                    showError();
                }
            }

            @Override public void onPageFinished(WebView view, String url) {
                // Never navigate back into a login form, recovery code or signed-out workspace.
                if (HOME.toString().equals(url) || url.equals(HOME + "login")) {
                    view.clearHistory();
                }
            }

            @Override public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError e) {
                if (request.isForMainFrame()) showError();
            }

            @Override public void onReceivedHttpError(WebView view, WebResourceRequest request, WebResourceResponse response) {
                if (request.isForMainFrame() && response.getStatusCode() >= 500) showError();
            }
        });
        loadHome();
    }

    private void showError() {
        web.setVisibility(View.GONE);
        progress.setVisibility(View.GONE);
        error.setVisibility(View.VISIBLE);
    }

    private void loadHome() {
        error.setVisibility(View.GONE);
        web.setVisibility(View.VISIBLE);
        web.loadUrl(HOME.toString());
    }

    private void back() {
        if (!web.isShown()) {
            finish();
            return;
        }
        // Give the workspace's own dismiss controls first chance at Back.
        web.evaluateJavascript("(() => {const el=document.querySelector('dialog[open] [aria-label=Đóng], .mt .veil');"
            + "if (!el || !el.getClientRects().length) return false; el.click(); return true;})()", handled -> {
                if (isFinishing() || isDestroyed() || "true".equals(handled)) return;
                if ((HOME + "login").equals(web.getUrl())) loadHome();
                else if (web.canGoBack()) web.goBack();
                else finish();
            });
    }

    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() { back(); }

    @Override protected void onPause() {
        web.onPause();
        CookieManager.getInstance().flush();
        super.onPause();
    }

    @Override protected void onResume() {
        super.onResume();
        web.onResume();
    }

    @Override protected void onDestroy() {
        ((android.view.ViewGroup) web.getParent()).removeView(web);
        web.destroy();
        super.onDestroy();
    }
}
