// Pure rules behind "Connect to Server…": an SMB share or NFS export mounted under Volumes.
import { ApiError } from "@/api/client";
import type { CreateRemoteMountRequest } from "@/api/generated/CreateRemoteMountRequest";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import type { MessageKey } from "@/i18n";

export type ServerForm = {
  kind: "smb" | "nfs";
  host: string;
  share: string;
  /** SMB only; empty means guest. */
  username: string;
  password: string;
  /** Folder name under Volumes; empty means "named after the share". */
  name: string;
};

export const EMPTY_SERVER: ServerForm = { kind: "smb", host: "", share: "", username: "", password: "", name: "" };

/** "photos" for `Photos/` or `/srv/photos`: the last part of the share, as a folder name. */
export function defaultMountName(share: string): string {
  const parts = share.split(/[/\\]/).filter(Boolean);
  return parts.at(-1)?.trim() ?? "";
}

/** "smb://nas/Photos" or "nfs://nas/srv/photos" typed in the host field: split into host and share. */
export function splitAddress(form: ServerForm): ServerForm {
  const [, scheme, host, rest = ""] = /^(smb|nfs):\/\/([^/]+)\/?(.*)$/i.exec(form.host.trim()) ?? [];
  if (!scheme || !host) return { ...form, host: form.host.trim() };
  const kind = scheme.toLowerCase() as ServerForm["kind"];
  const share = rest ? (kind === "nfs" ? `/${rest}` : decodeURIComponent(rest)) : form.share;
  return { ...form, kind, host, share };
}

/** What is missing before connecting, or null. */
export function serverProblem(form: ServerForm): "host" | "share" | null {
  if (form.host.trim() === "") return "host";
  if (form.share.trim() === "") return "share";
  return null;
}

export function toMountRequest(form: ServerForm): CreateRemoteMountRequest {
  const smbLogin = form.kind === "smb" && form.username.trim() !== "";
  return {
    kind: form.kind,
    host: form.host.trim(),
    share: form.share.trim(),
    name: form.name.trim() || defaultMountName(form.share),
    username: smbLogin ? form.username.trim() : undefined,
    password: smbLogin ? form.password : undefined,
  };
}

/** Translation key for a saved mount that did not mount, or a refused request; null when mounted. */
export function mountProblemKey(result: RemoteMountDto | unknown): MessageKey | null {
  if (result && typeof result === "object" && "state" in result) {
    const state = (result as RemoteMountDto).state;
    if (state === "mounted") return null;
    return state === "helperMissing" ? "files.connect.error.helper" : "files.connect.error.mount";
  }
  const code = result instanceof ApiError ? result.code : "";
  if (code === "conflict") return "files.connect.error.nameTaken";
  if (code === "invalid") return "files.connect.error.invalid";
  return "files.error.generic";
}
