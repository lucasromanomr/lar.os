// Requests that report upload progress: `fetch` cannot, so these use XMLHttpRequest.
import { ApiError, notifyUnauthorized } from "./client";

export type ProgressOptions = {
  signal?: AbortSignal;
  /** Bytes of the body sent so far. */
  onProgress?: (sentBytes: number) => void;
};

/**
 * Sends `body` and resolves with the JSON answer. Rejects with ApiError: the server's `code`,
 * `network` when the connection failed, `aborted` when cancelled.
 */
export function sendWithProgress<T>(method: string, url: string, body: Blob, { signal, onProgress }: ProgressOptions = {}): Promise<T> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(new ApiError(0, "aborted", "upload cancelled"));
    const xhr = new XMLHttpRequest();
    xhr.open(method, url);
    xhr.responseType = "json";
    xhr.setRequestHeader("Content-Type", "application/octet-stream");
    xhr.upload.onprogress = (event) => onProgress?.(event.loaded);
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) return resolve(xhr.response as T);
      // An expired session goes back to sign-in, as with every other call.
      if (xhr.status === 401) notifyUnauthorized();
      const answer = xhr.response as { error?: string; code?: string } | null;
      reject(new ApiError(xhr.status, answer?.code ?? `http_${xhr.status}`, answer?.error ?? xhr.statusText));
    };
    xhr.onerror = () => reject(new ApiError(0, "network", "upload failed"));
    xhr.onabort = () => reject(new ApiError(0, "aborted", "upload cancelled"));
    signal?.addEventListener("abort", () => xhr.abort(), { once: true });
    xhr.send(body);
  });
}
