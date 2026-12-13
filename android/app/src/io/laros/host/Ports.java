package io.laros.host;

import java.util.HashSet;
import java.util.Set;

/** Guest output is untrusted. Only numeric ports can reach the emulator monitor. */
final class Ports {
    static Set<Integer> parse(String line, int panel) {
        Set<Integer> ports = new HashSet<>();
        if (!line.matches("LAR_PORTS( [0-9]{1,5}){0,128}")) return null;
        for (String number : line.substring(9).trim().split(" ")) {
            if (number.isEmpty()) continue;
            int port = Integer.parseInt(number);
            if (port >= 1024 && port <= 65535 && port != panel && port != 3000
                    && port != 2375 && port != 2376) ports.add(port);
        }
        return ports;
    }
}
