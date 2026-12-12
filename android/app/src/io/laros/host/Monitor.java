package io.laros.host;

import android.net.LocalSocket;
import android.net.LocalSocketAddress;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.HashSet;
import java.util.Set;
import org.json.JSONException;
import org.json.JSONObject;

/** QMP is accessible only through a socket inside this app's private directory. */
final class Monitor {
    private final Set<Integer> forwarded = new HashSet<>();

    void sync(String socketPath, Set<Integer> desired) throws IOException, JSONException {
        if (forwarded.equals(desired)) return;
        try (LocalSocket socket = new LocalSocket()) {
            socket.connect(new LocalSocketAddress(socketPath, LocalSocketAddress.Namespace.FILESYSTEM));
            socket.setSoTimeout(2500);
            BufferedReader input = new BufferedReader(new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
            if (!new JSONObject(input.readLine()).has("QMP")) throw new IOException("Missing QMP handshake");
            request(socket, input, new JSONObject().put("execute", "qmp_capabilities"));
            for (int port : new HashSet<>(forwarded)) {
                if (!desired.contains(port) && command(socket, input, "hostfwd_remove lan tcp:127.0.0.1:" + port))
                    forwarded.remove(port);
            }
            for (int port : desired) {
                if (!forwarded.contains(port) && command(socket, input, "hostfwd_add lan tcp:127.0.0.1:" + port + "-:" + port))
                    forwarded.add(port);
            }
        }
    }

    private static boolean command(LocalSocket socket, BufferedReader input, String command)
            throws IOException, JSONException {
        JSONObject args = new JSONObject().put("command-line", command);
        JSONObject request = new JSONObject().put("execute", "human-monitor-command").put("arguments", args);
        return request(socket, input, request).getString("return").trim().isEmpty();
    }

    private static JSONObject request(LocalSocket socket, BufferedReader input, JSONObject command)
            throws IOException, JSONException {
        socket.getOutputStream().write((command.toString() + "\n").getBytes(StandardCharsets.UTF_8));
        for (String line; (line = input.readLine()) != null;) {
            JSONObject result = new JSONObject(line);
            if (result.has("return")) return result;
            if (result.has("error")) break;
        }
        throw new IOException("Monitor unavailable");
    }
}
