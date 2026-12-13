package io.laros.host;

import android.Manifest;
import android.app.Activity;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.TextView;
import android.widget.Toast;
import io.laros.host.HostService.State;

/** Native controls for the local server. Incoming intents never start a machine or supply a URL. */
public final class MainActivity extends Activity {
    private final Runnable listener = this::render;
    private TextView status, detail;
    private Button start, stop, open;

    @Override protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.launcher);
        if (Build.VERSION.SDK_INT >= 35) {
            findViewById(R.id.screen).setOnApplyWindowInsetsListener((view, insets) -> {
                android.graphics.Insets safe = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                view.setPadding(safe.left, safe.top, safe.right, safe.bottom);
                return insets;
            });
        }
        status = findViewById(R.id.status);
        detail = findViewById(R.id.detail);
        start = findViewById(R.id.start);
        stop = findViewById(R.id.stop);
        open = findViewById(R.id.open);
        start.setOnClickListener(view -> startServer());
        stop.setOnClickListener(view -> HostService.stop(this));
        open.setOnClickListener(view -> showPanel());
    }

    @Override protected void onStart() {
        super.onStart();
        HostService.observe(listener);
        render();
    }

    @Override protected void onResume() {
        super.onResume();
        render();
    }

    @Override protected void onStop() {
        HostService.forget(listener);
        super.onStop();
    }

    private void startServer() {
        HostService.start(this);
        if (Build.VERSION.SDK_INT >= 33 && HostService.current(this).active()
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                && !getPreferences(MODE_PRIVATE).getBoolean("asked", false)) {
            getPreferences(MODE_PRIVATE).edit().putBoolean("asked", true).apply();
            requestPermissions(new String[] { Manifest.permission.POST_NOTIFICATIONS }, 1);
        }
    }

    private void showPanel() {
        if (HostService.current(this) != State.READY) return;
        Uri panel = Uri.parse(Machine.url());
        if (!"http".equals(panel.getScheme()) || !"127.0.0.1".equals(panel.getHost())) return;
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, panel).addCategory(Intent.CATEGORY_BROWSABLE));
        } catch (ActivityNotFoundException | SecurityException unavailable) {
            Toast.makeText(this, R.string.browser_error, Toast.LENGTH_LONG).show();
        }
    }

    private void render() {
        State state = HostService.current(this);
        status.setText(state.title);
        detail.setText(state.hint);
        start.setText(state == State.STOPPED ? R.string.start : R.string.retry);
        start.setVisibility(state.active() ? View.GONE : View.VISIBLE);
        open.setVisibility(state == State.READY ? View.VISIBLE : View.GONE);
        stop.setVisibility(state.active() && state != State.STOPPING ? View.VISIBLE : View.GONE);
        findViewById(R.id.progress).setVisibility(state.active() && state != State.READY ? View.VISIBLE : View.GONE);
        NotificationManager manager = getSystemService(NotificationManager.class);
        NotificationChannel channel = manager.getNotificationChannel(HostService.CHANNEL);
        boolean blocked = !manager.areNotificationsEnabled()
            || (channel != null && channel.getImportance() == NotificationManager.IMPORTANCE_NONE);
        findViewById(R.id.no_notifications).setVisibility(state.active() && blocked ? View.VISIBLE : View.GONE);
    }
}
