// Rules for the Google Drive screens: checks mirrored from the server, and how a state reads.
import type { CloudDrive, CloudDriveState } from "@/api/cloudDrives";
import type { BadgeTone } from "@/design";

/** What the person types in the first step of "Connect Google Drive". */
export type DriveForm = { name: string; clientId: string; clientSecret: string };

export const DEFAULT_DRIVE_FORM: DriveForm = { name: "Google Drive", clientId: "", clientSecret: "" };

export type DriveFormProblem = "name" | "clientId" | "clientSecret";

const CLIENT_VALUE = /^[A-Za-z0-9_][A-Za-z0-9._-]*$/;
const NAME_MAX = 64;

/** The folder name under Volumes/: one path part, no leading dot, no control characters. */
export function driveNameOk(name: string): boolean {
  const trimmed = name.trim();
  // oxlint-disable-next-line no-control-regex -- control characters are exactly what is refused.
  return trimmed.length > 0 && trimmed.length <= NAME_MAX && !trimmed.startsWith(".") && !/[/\\\u0000-\u001f\u007f]/.test(trimmed);
}

/** The first field the server would refuse, so the dialog can point at it before sending. */
export function driveFormProblem(form: DriveForm): DriveFormProblem | null {
  if (!driveNameOk(form.name)) return "name";
  if (!CLIENT_VALUE.test(form.clientId.trim())) return "clientId";
  if (!CLIENT_VALUE.test(form.clientSecret.trim())) return "clientSecret";
  return null;
}

/**
 * A rough look at the pasted address before sending it: the address bar of the tab that did
 * not load. The server does the real check (state, host, port).
 */
export function looksLikeReturnAddress(text: string): boolean {
  try {
    const url = new URL(text.trim());
    const local = url.hostname === "127.0.0.1" || url.hostname === "localhost";
    return local && (url.searchParams.has("code") || url.searchParams.has("error"));
  } catch {
    return false;
  }
}

/** Badge colour for a drive's state. */
export function stateTone(state: CloudDriveState): BadgeTone {
  if (state === "mounted") return "success";
  if (state === "error" || state === "helperMissing") return "danger";
  if (state === "mounting") return "accent";
  return "neutral";
}

/** rclone says `invalid_grant` when the person removed the access at Google: reconnecting fixes it. */
export function accessRevoked(drive: Pick<CloudDrive, "error">): boolean {
  return drive.error?.includes("invalid_grant") ?? false;
}

/** The drive's folder relative to the files root, for opening it in Files. */
export function driveFolder(drive: Pick<CloudDrive, "mountPoint" | "state">): string | null {
  if (drive.state !== "mounted" || !drive.mountPoint) return null;
  const name = drive.mountPoint.split("/").filter(Boolean).at(-1);
  return name ? `Volumes/${name}` : null;
}
