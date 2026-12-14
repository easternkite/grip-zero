package com.easternkite.gripzero;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ConfigurationInfo;
import android.graphics.Color;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.TextView;

/**
 * Launcher gate (v0.3.4): GRIP ZERO needs OpenGL ES 3.0 (the
 * GLES fallback profile for old GPUs such as the Galaxy S10+
 * Mali-G76, which is GLES 3.2) or Vulkan. On a device below
 * GLES 3.0 neither renderer path can start, so show a Korean
 * explanation instead of handing off to the NativeActivity,
 * which would die on a black screen. Supported devices are
 * forwarded immediately and this activity finishes.
 */
public class GripZeroLauncherActivity extends Activity {

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        ActivityManager am = (ActivityManager) getSystemService(Context.ACTIVITY_SERVICE);
        ConfigurationInfo info = am != null ? am.getDeviceConfigurationInfo() : null;
        int glEsVersion = info != null ? info.reqGlEsVersion : 0;
        if (glEsVersion < 0x00030000) {
            TextView message = new TextView(this);
            message.setText("GRIP ZERO\uB97C \uC2E4\uD589\uD560 \uC218 \uC5C6\uC2B5\uB2C8\uB2E4.\n\n"
                    + "\uC774 \uAE30\uAE30\uB294 OpenGL ES 3.0\uC744 \uC9C0\uC6D0\uD558\uC9C0 \uC54A\uC544 \uAC8C\uC784\uC744 \uD45C\uC2DC\uD560 \uC218 \uC5C6\uC2B5\uB2C8\uB2E4.\n"
                    + "OpenGL ES 3.0 \uC774\uC0C1\uC744 \uC9C0\uC6D0\uD558\uB294 \uAE30\uAE30\uC5D0\uC11C \uB2E4\uC2DC \uC2DC\uB3C4\uD574 \uC8FC\uC138\uC694.");
            message.setTextColor(Color.WHITE);
            message.setTextSize(18);
            message.setGravity(Gravity.CENTER);
            message.setPadding(64, 64, 64, 64);
            message.setBackgroundColor(Color.BLACK);
            setContentView(message);
            return;
        }
        startActivity(new Intent(this, GripZeroActivity.class));
        finish();
    }
}
