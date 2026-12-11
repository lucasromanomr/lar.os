/** Reads a picked file as base64 (without the `data:` prefix), the way the API takes it. */
export function fileToBase64(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).replace(/^data:[^,]*,/, ""));
    reader.onerror = () => reject(reader.error ?? new Error("read failed"));
    reader.readAsDataURL(file);
  });
}

/** Bytes of a base64 text. */
export function base64ToBytes(base64: string): Uint8Array<ArrayBuffer> {
  const text = atob(base64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i += 1) bytes[i] = text.charCodeAt(i);
  return bytes;
}

/** `laros-settings-2026-12-11.larsettings`, with the local date. */
export function settingsFileName(now: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `laros-settings-${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}.larsettings`;
}

/** Hands the browser a file to save. */
export function saveFile(base64: string, name: string): void {
  const url = URL.createObjectURL(new Blob([base64ToBytes(base64)], { type: "application/octet-stream" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
