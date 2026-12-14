package com.easternkite.gripzero;

import android.app.NativeActivity;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/**
 * GRIP ZERO launcher activity: the Bevy NativeActivity plus immersive
 * fullscreen. Status and navigation bars stay hidden during gameplay
 * and reappear transiently on an edge swipe
 * (BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE), then auto-hide again.
 */
public class GripZeroActivity extends NativeActivity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        // Black window from the first frame: the native renderer
        // needs a moment to bring up its surface, and a white
        // flash reads as a hang on old phones.
        getWindow().setBackgroundDrawable(new ColorDrawable(Color.BLACK));
        super.onCreate(savedInstanceState);
        applyImmersiveMode();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveMode();
        }
    }

    private void applyImmersiveMode() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // API 30+: WindowInsetsController (targetSdk 35 path).
            getWindow().setDecorFitsSystemWindows(false);
            WindowInsetsController controller = getWindow().getInsetsController();
            if (controller != null) {
                controller.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(WindowInsets.Type.statusBars()
                        | WindowInsets.Type.navigationBars());
            }
        } else {
            // API 26-29: immersive-sticky system UI flags (same swipe-to-
            // reveal transient behaviour).
            getWindow().getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }
}
