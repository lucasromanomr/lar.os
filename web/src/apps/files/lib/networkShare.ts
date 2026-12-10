// Pure rules behind "Share on Network…" (SMB shares, `docs/features/shares.md`).
import { ApiError } from "@/api/client";
import type { MessageKey } from "@/i18n";

/** How other computers reach a share: Finder's "Connect to Server" and Windows Explorer. */
export function shareAddresses(host: string, name: string): { smb: string; windows: string } {
  const safe = encodeURIComponent(name);
  return { smb: `smb://${host}/${safe}`, windows: `\\\\${host}\\${name}` };
}

/** Translation key for a refused change. */
export function networkErrorKey(error: unknown): MessageKey {
  const code = error instanceof ApiError ? error.code : "";
  if (code === "conflict") return "files.network.error.nameTaken";
  if (code === "unavailable") return "files.network.error.samba";
  if (code === "invalid") return "files.network.error.invalid";
  return "files.error.generic";
}
