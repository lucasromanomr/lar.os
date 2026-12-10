// Large files go up in parts; a part lost to a dropped connection is resent from where the
// server stopped, after a pause, instead of starting the whole file again.
import { ApiError } from "@/api/client";
import type { FileEntry } from "@/api/files";
import { uploadsApi } from "@/api/uploads";

/** Files from this size go in parts; smaller ones in one request. */
export const RESUMABLE_FROM_BYTES = 32 * 1024 * 1024;
/** Size of each part: small enough to lose little, large enough to keep requests few. */
export const PART_BYTES = 8 * 1024 * 1024;
/** Pauses before each new try after a failure; past the last one the upload fails. */
export const RETRY_DELAYS_MS = [1000, 2000, 4000, 8000, 15000, 30000, 30000, 30000];

export type ResumableOptions = {
  overwrite?: boolean;
  signal?: AbortSignal;
  onProgress?: (sentBytes: number) => void;
  /** Called when the connection failed and a new try waits; progress resets it. */
  onRetry?: (attempt: number) => void;
};

/** Failures worth waiting out: the network, the server restarting, or a part it already had. */
export function isRetryable(error: unknown): boolean {
  if (!(error instanceof ApiError)) return false;
  return error.code === "network" || error.code === "upload_offset" || error.code === "upload_busy" || error.status >= 500;
}

const pause = (ms: number, signal?: AbortSignal) =>
  new Promise<void>((done, fail) => {
    const timer = setTimeout(done, ms);
    signal?.addEventListener("abort", () => {
      clearTimeout(timer);
      fail(new ApiError(0, "aborted", "upload cancelled"));
    }, { once: true });
  });

/** Uploads `file` into `dir` in parts; resolves with the saved file. */
export async function uploadResumable(dir: string, file: File, options: ResumableOptions = {}, api = uploadsApi): Promise<FileEntry> {
  const { overwrite = false, signal, onProgress, onRetry } = options;
  const { id } = await api.start({ dir, name: file.name, size: file.size, overwrite });
  let offset = 0;
  let failures = 0;
  let resync = false;
  try {
    for (;;) {
      try {
        // After a failure the server says how much it kept: that may be more than the last answer.
        if (resync) offset = (await api.status(id)).received;
        resync = false;
        const from = offset;
        const answer = await api.sendPart(id, from, file.slice(from, from + PART_BYTES), {
          signal,
          onProgress: (sent) => onProgress?.(from + sent),
        });
        failures = 0;
        if (answer.entry) return answer.entry;
        offset = answer.received;
      } catch (error) {
        const delay = RETRY_DELAYS_MS[failures];
        if (!isRetryable(error) || delay === undefined || signal?.aborted) throw error;
        failures += 1;
        onRetry?.(failures);
        await pause(delay, signal);
        resync = true;
      }
    }
  } catch (error) {
    // Whatever stopped it, the half-sent bytes are no use to anyone: free the space.
    void api.cancel(id).catch(() => undefined);
    throw error;
  }
}
