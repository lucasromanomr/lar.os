package io.laros.host;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import java.util.HashSet;
import java.util.Set;

/** Owns one user-started machine. Only its blocking run loop leaves the main thread. */
public final class HostService extends Service {
    enum State {
        STOPPED(R.string.stopped, R.string.stopped_hint),
        PREPARING(R.string.preparing, R.string.preparing_hint),
        BOOTING(R.string.booting, R.string.booting_hint),
        READY(R.string.ready, R.string.ready_hint),
        STOPPING(R.string.stopping, R.string.stopping_hint),
        INTERRUPTED(R.string.failed, R.string.failed_hint),
        BLOCKED(R.string.failed, R.string.blocked);

        final int title, hint;
        State(int title, int hint) { this.title = title; this.hint = hint; }
        boolean active() { return this == PREPARING || this == BOOTING || this == READY || this == STOPPING; }
    }

    static final String CHANNEL = "server";
    private static final int ID = 1;
    private static final String START = "io.laros.host.START";
    private static final String STOP = "io.laros.host.STOP";
    private static final Set<Runnable> observers = new HashSet<>();
    private static State state;
    private final Handler main = new Handler(Looper.getMainLooper());
    private Machine machine;
    private boolean stopRequested;
    private PowerManager.WakeLock lock;
    private PendingIntent stopAction;

    static void observe(Runnable listener) { observers.add(listener); }
    static void forget(Runnable listener) { observers.remove(listener); }

    static State current(Context context) {
        if (state == null) {
            boolean interrupted = context.getSharedPreferences(CHANNEL, MODE_PRIVATE).getBoolean("interrupted", false);
            state = interrupted ? State.INTERRUPTED : State.STOPPED;
        }
        return state;
    }

    private static void publish(Context context, State next) {
        state = next;
        // An Android process kill may skip onDestroy. Never infer that an old session is still running.
        context.getSharedPreferences(CHANNEL, MODE_PRIVATE).edit()
            .putBoolean("interrupted", next != State.STOPPED).apply();
        for (Runnable listener : observers) listener.run();
    }

    static void start(Context context) {
        if (current(context).active()) return;
        publish(context, State.PREPARING);
        try {
            context.startForegroundService(new Intent(context, HostService.class).setAction(START));
        } catch (RuntimeException denied) {
            publish(context, State.BLOCKED);
        }
    }

    static void stop(Context context) {
        context.startService(new Intent(context, HostService.class).setAction(STOP));
    }

    @Override public IBinder onBind(Intent intent) { return null; }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (machine != null) {
            if (STOP.equals(action) && state != State.STOPPING) {
                stopRequested = true;
                update(State.STOPPING);
                machine.stop();
            }
        } else if (START.equals(action) && state == State.PREPARING) {
            launch();
        } else {
            stopSelf(startId);
        }
        return START_NOT_STICKY;
    }

    private void launch() {
        try {
            getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, getString(R.string.channel), NotificationManager.IMPORTANCE_LOW));
            stopAction = PendingIntent.getService(this, 0, new Intent(this, HostService.class).setAction(STOP),
                PendingIntent.FLAG_CANCEL_CURRENT | PendingIntent.FLAG_IMMUTABLE);
            Notification notification = notification(State.PREPARING);
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            } else {
                startForeground(ID, notification);
            }
            lock = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LarOS:server");
            // The visible server session has no time limit. Release on every exit and onDestroy.
            lock.acquire();
            stopRequested = false;
            machine = new Machine(getApplicationContext());
            Machine session = machine;
            new Thread(() -> runMachine(session), "LarOS-server").start();
        } catch (Exception | LinkageError failure) {
            finish(State.BLOCKED);
        }
    }

    private void runMachine(Machine session) {
        try {
            session.run(code -> main.post(() -> {
                if (machine != session || state == State.STOPPING) return;
                if (code == 2 && state == State.PREPARING) update(State.BOOTING);
                if (code == 3) update(State.READY);
                if (code == 4) update(State.STOPPING);
            }));
        } catch (Exception | LinkageError failure) {
            // Report the interruption without leaking the machine's command line or private paths.
        } finally {
            main.post(() -> finish(stopRequested ? State.STOPPED : State.INTERRUPTED));
        }
    }

    private void update(State next) {
        if (next == state) return;
        publish(this, next);
        try {
            getSystemService(NotificationManager.class).notify(ID, notification(next));
        } catch (SecurityException denied) {
            // Notification permission can change while the server runs. The in-app Stop still works.
        }
    }

    private Notification notification(State status) {
        PendingIntent controls = PendingIntent.getActivity(this, 0,
            new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE);
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.house).setContentTitle(getString(status.title))
            .setContentText(getString(R.string.notification_hint)).setContentIntent(controls)
            .setShowWhen(false).setOngoing(true).setOnlyAlertOnce(true).setCategory(Notification.CATEGORY_SERVICE);
        if (Build.VERSION.SDK_INT >= 31) builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        if (status != State.STOPPING) {
            Notification.Action.Builder stop = new Notification.Action.Builder(null, getString(R.string.stop), stopAction);
            if (Build.VERSION.SDK_INT >= 31) stop.setAuthenticationRequired(true);
            builder.addAction(stop.build());
        }
        return builder.build();
    }

    private void release() {
        if (lock != null && lock.isHeld()) lock.release();
        if (stopAction != null) stopAction.cancel();
    }

    private void finish(State outcome) {
        machine = null;
        release();
        stopForeground(STOP_FOREGROUND_REMOVE);
        publish(this, outcome);
        stopSelf();
    }

    @Override public void onDestroy() {
        if (machine != null) machine.stop();
        release();
        super.onDestroy();
    }
}
