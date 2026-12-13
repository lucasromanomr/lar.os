package io.laros.host;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.InterruptedIOException;
import java.io.RandomAccessFile;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.function.BooleanSupplier;
import java.util.zip.GZIPInputStream;

/** The APK signature authenticates the seed. Never replace a user's existing disk. */
final class GuestDisk {
    static final long CAPACITY = 12L << 30;
    static final long SEED = 1L << 30;

    static void unpack(File target, InputStream source, BooleanSupplier cancelled) throws IOException {
        File part = new File(target.getParentFile(), target.getName() + ".part");
        if (target.exists()) throw new IOException("Existing disk");
        try {
            try (InputStream input = new GZIPInputStream(new BufferedInputStream(source), 65536);
                 RandomAccessFile output = new RandomAccessFile(part, "rw")) {
                output.setLength(0);
                byte[] buf = new byte[65536];
                long size = 0;
                for (int n; (n = input.read(buf)) != -1;) {
                    if (cancelled.getAsBoolean()) throw new InterruptedIOException();
                    size += n;
                    if (size > SEED) throw new IOException("Oversized disk image");
                    int i = 0;
                    while (i < n && buf[i] == 0) i++;
                    if (i < n) {
                        output.seek(size - n);
                        output.write(buf, 0, n);
                    }
                }
                if (size != SEED) throw new IOException("Incomplete disk image");
                output.setLength(CAPACITY);
                output.getFD().sync();
            }
            Files.move(part.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE);
        } finally {
            Files.deleteIfExists(part.toPath());
        }
    }
}
