package io.laros.host;

import android.app.ActivityManager;
import android.content.Context;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.os.SystemClock;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.Proxy;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.function.IntConsumer;

/** One user-started guest. No network-facing management service on Android. */
final class Machine {
    private static volatile int panel;
    private final Context context;
    private final File home;
    private volatile boolean stopping;
    private volatile boolean engine;
    private volatile Set<Integer> desired;

    Machine(Context context) {
        this.context = context;
        home = context.getDir("machine", Context.MODE_PRIVATE);
    }

    static String url() { return "http://127.0.0.1:" + panel + "/"; }
    void stop() { stopping = true; }

    private void prepare() throws IOException {
        File disk = new File(home, "disk.raw");
        if (!disk.exists()) {
            if (home.getUsableSpace() < (2L << 30)) throw new IOException("Insufficient free space");
            try (InputStream source = context.getAssets().open("disk.gz")) {
                GuestDisk.unpack(disk, source, () -> stopping);
            }
        }
        if (disk.length() != GuestDisk.CAPACITY) throw new IOException("Invalid private disk size");
        // The kernel and modules on the disk must stay paired across app upgrades.
        for (String name : new String[]{"kernel", "boot.cpio.gz"}) {
            File file = new File(home, name);
            if (file.exists()) continue;
            File temp = new File(home, name + ".part");
            try (InputStream input = context.getAssets().open(name);
                 FileOutputStream out = new FileOutputStream(temp)) {
                byte[] buf = new byte[65536];
                for (int n; (n = input.read(buf)) != -1;) out.write(buf, 0, n);
                out.getFD().sync();
            }
            Files.move(temp.toPath(), file.toPath());
        }
        File port = new File(home, "panel");
        if (!port.exists()) {
            int value = 49152 + new SecureRandom().nextInt(16384);
            Files.write(port.toPath(), Integer.toString(value).getBytes(StandardCharsets.US_ASCII));
        }
        panel = Integer.parseInt(new String(Files.readAllBytes(port.toPath()), StandardCharsets.US_ASCII));
        if (panel < 49152 || panel > 65535) throw new IOException("Invalid local port");
    }

    private String dns() {
        ConnectivityManager cm = context.getSystemService(ConnectivityManager.class);
        LinkProperties link = cm.getLinkProperties(cm.getActiveNetwork());
        if (link != null) {
            for (InetAddress address : link.getDnsServers()) {
                if (address instanceof Inet4Address && !address.isLoopbackAddress())
                    return " lar.dns=" + address.getHostAddress();
            }
        }
        return "";
    }

    private Process launch() throws IOException {
        File dir = new File(context.getApplicationInfo().nativeLibraryDir);
        String[] libs = dir.list((folder, name) -> name.startsWith("libdep_") && name.endsWith(".so"));
        if (libs == null || !new File(dir, "libqemu.so").canExecute()) throw new IOException("Missing ARM64 runtime");
        Arrays.sort(libs);
        String preload = String.join(":", libs);
        List<String> args = new ArrayList<>();
        File loader = new File(dir, "libloader.so");
        if (loader.exists()) args.addAll(Arrays.asList(loader.getPath(), "--library-path", dir.getPath(),
            "--preload", preload));
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        context.getSystemService(ActivityManager.class).getMemoryInfo(memory);
        long ram = Math.max(1024, Math.min(3072, memory.totalMem / (3L << 20)));
        args.addAll(Arrays.asList(new File(dir, "libqemu.so").getPath(),
            "-nodefaults", "-display", "none", "-no-reboot", "-machine", "virt,accel=tcg", "-cpu", "max",
            "-m", Long.toString(ram), "-smp", "2", "-kernel", "kernel", "-initrd", "boot.cpio.gz",
            "-append", "console=ttyAMA0 panic=1 loglevel=4" + dns(),
            "-drive", "if=none,file=disk.raw,format=raw,id=disk", "-device", "virtio-blk-pci,drive=disk",
            "-netdev", "user,id=lan,hostfwd=tcp:127.0.0.1:" + panel + "-:3000",
            "-device", "virtio-net-pci,netdev=lan,romfile=", "-serial", "stdio", "-monitor", "none",
            "-qmp", "unix:ctrl.sock,server=on,wait=off"));
        ProcessBuilder builder = new ProcessBuilder(args).directory(home).redirectErrorStream(true);
        builder.environment().put("TMPDIR", context.getCacheDir().getPath());
        builder.environment().put("HOME", home.getPath());
        if (loader.exists()) builder.environment().put("GLIBC_TUNABLES", "glibc.pthread.rseq=0");
        else {
            builder.environment().put("LD_LIBRARY_PATH", dir.getPath());
            if (!preload.isEmpty()) builder.environment().put("LD_PRELOAD", preload);
        }
        return builder.start();
    }

    private void readConsole(Process vm) {
        try (BufferedReader reader = new BufferedReader(
                new InputStreamReader(vm.getInputStream(), StandardCharsets.UTF_8))) {
            for (String line; (line = reader.readLine()) != null;) {
                if (line.equals("LAR_ENGINE_READY")) engine = true;
                if (line.startsWith("LAR_PORTS") && line.length() <= 800) {
                    Set<Integer> next = Ports.parse(line, panel);
                    if (next != null) desired = next;
                }
            }
        } catch (IOException closed) {
            // Process termination closes the pipe. Never log console contents.
        }
    }

    private boolean healthy() {
        HttpURLConnection conn = null;
        try {
            conn = (HttpURLConnection) new URL(url() + "api/health").openConnection(Proxy.NO_PROXY);
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(1500);
            conn.setReadTimeout(3000);
            if (conn.getResponseCode() != 200) return false;
            try (InputStream input = conn.getInputStream()) {
                return input.read() == 'o' && input.read() == 'k' && input.read() == -1;
            }
        } catch (IOException unavailable) {
            return false;
        } finally {
            if (conn != null) conn.disconnect();
        }
    }

    void run(IntConsumer status) throws Exception {
        status.accept(1);
        if (stopping) return;
        prepare();
        if (stopping) return;
        status.accept(2);
        File socket = new File(home, "ctrl.sock");
        Files.deleteIfExists(socket.toPath());
        Process vm = launch();
        try {
            new Thread(() -> readConsole(vm), "LarOS-console").start();
            Monitor monitor = new Monitor();
            boolean ready = false;
            long deadline = SystemClock.elapsedRealtime() + 300000;
            while (!stopping && !vm.waitFor(1000, TimeUnit.MILLISECONDS)) {
                if (!ready && SystemClock.elapsedRealtime() > deadline) throw new IOException("Guest boot timeout");
                if (desired != null) monitor.sync(socket.getPath(), desired);
                if (!ready && engine && healthy()) {
                    ready = true;
                    status.accept(3);
                }
            }
        } finally {
            if (vm.isAlive()) {
                status.accept(4);
                try {
                    vm.getOutputStream().write("shutdown\n".getBytes(StandardCharsets.US_ASCII));
                    vm.getOutputStream().flush();
                    vm.waitFor(45, TimeUnit.SECONDS);
                } finally {
                    if (vm.isAlive()) vm.destroyForcibly().waitFor();
                }
            }
        }
    }
}
