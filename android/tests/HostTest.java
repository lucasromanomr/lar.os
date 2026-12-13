package io.laros.host;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Set;
import java.util.zip.GZIPOutputStream;

public final class HostTest {
    public static void main(String[] args) throws Exception {
        assert Ports.parse("LAR_PORTS", 55000).isEmpty();
        assert Ports.parse("LAR_PORTS 5230 8080 5230", 55000).equals(Set.of(5230, 8080));
        assert Ports.parse("LAR_PORTS 0 22 2375 2376 3000 55000 65536", 55000).isEmpty();
        assert Ports.parse("LAR_PORTS 5230\nquit", 55000) == null;
        assert Ports.parse("LAR_PORTS -1", 55000) == null;
        assert Ports.parse("LAR_PORTS 12345678901234", 55000) == null;
        assert Ports.parse("log: LAR_PORTS 5230", 55000) == null;
        File disk = new File(args[0], "test.raw");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (GZIPOutputStream out = new GZIPOutputStream(bytes)) {
            out.write(new byte[]{1, 2, 3});
        }
        for (boolean cancel : new boolean[]{true, false}) {
            try {
                GuestDisk.unpack(disk, new ByteArrayInputStream(bytes.toByteArray()), () -> cancel);
                throw new AssertionError("Incomplete disk accepted");
            } catch (IOException expected) {
                assert !disk.exists();
                assert !new File(args[0], "test.raw.part").exists();
            }
        }
        if (args.length > 1) {
            try (var input = Files.newInputStream(new File(args[1]).toPath())) {
                GuestDisk.unpack(disk, input, () -> false);
            }
            assert disk.length() == GuestDisk.CAPACITY;
            Files.delete(disk.toPath());
        }
        Files.writeString(disk.toPath(), "saved");
        try {
            GuestDisk.unpack(disk, new ByteArrayInputStream(bytes.toByteArray()), () -> false);
            throw new AssertionError("Replaced persistent volume");
        } catch (IOException expected) {
            assert Files.readString(disk.toPath()).equals("saved");
        }
        System.out.println("Port filtering, disk interruption and persistence passed");
    }
}
