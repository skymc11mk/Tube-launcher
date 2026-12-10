package io.github.juanluci.starling;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.PermissionRequest;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.util.List;

/**
 * Tube Launcher's voice room: a Jitsi Meet room shown full screen inside the app, with the
 * microphone. Opened by tubevoice://<room name> (the launcher's Voice Room and Join Room buttons)
 * or by a room link, https://meet.jit.si/TubeVoice-<code>, tapped anywhere. Back leaves it.
 */
public class VoiceActivity extends Activity {
    /** The Jitsi server. A server that asks nobody to sign in can be named here instead. */
    private static final String HOST = "meet.jit.si";
    private static final int MIC = 41;
    private WebView web;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        setContentView(web, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setJavaScriptCanOpenWindowsAutomatically(true);
        s.setUserAgentString(s.getUserAgentString().replace("; wv", ""));
        CookieManager cookies = CookieManager.getInstance();
        cookies.setAcceptCookie(true);
        cookies.setAcceptThirdPartyCookies(web, true);
        web.setWebViewClient(new WebViewClient());
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onPermissionRequest(final PermissionRequest request) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        // The microphone only: a room does not get the camera.
                        for (String resource : request.getResources()) {
                            if (PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resource)) {
                                request.grant(new String[] {resource});
                                return;
                            }
                        }
                        request.deny();
                    }
                });
            }
        });
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MIC);
        }
        load(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        load(intent);
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        if (code == MIC && results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            web.reload();
        }
    }

    /**
     * The room named by tubevoice://<name>, or by the first part of a room link's path: letters,
     * digits, - and _ only, and a link opens only a Tube Launcher room (TubeVoice-...).
     */
    private void load(Intent intent) {
        Uri data = intent == null ? null : intent.getData();
        String room = null;
        if (data != null) {
            if ("tubevoice".equals(data.getScheme())) {
                room = data.getHost();
            } else {
                List<String> path = data.getPathSegments();
                if (path != null && !path.isEmpty() && path.get(0).startsWith("TubeVoice-")) {
                    room = path.get(0);
                }
            }
        }
        if (room == null || !room.matches("[A-Za-z0-9_-]{1,64}")) {
            finish();
            return;
        }
        web.loadUrl("https://" + HOST + "/" + room + "#config.disableDeepLinking=true");
    }

    @Override
    public void onBackPressed() {
        if (web.canGoBack()) {
            web.goBack();
        } else {
            finish();
        }
    }

    @Override
    protected void onDestroy() {
        if (web != null) {
            web.loadUrl("about:blank");
            web.destroy();
        }
        super.onDestroy();
    }
}
