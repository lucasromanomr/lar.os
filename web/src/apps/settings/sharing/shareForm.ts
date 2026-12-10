// Client-side checks for shares and the Time Machine destination. They mirror the server's rules
// so the dialog can point at the wrong field; the server still has the last word.

import type { CreateShareRequest } from "@/api/generated/CreateShareRequest";
import type { ShareDto } from "@/api/generated/ShareDto";
import type { MessageKey } from "@/i18n";

export type ShareForm = { name: string; path: string; readOnly: boolean; guestAccess: boolean; users: string };

export type FormErrors = Partial<Record<"name" | "path" | "users", MessageKey>>;

const RESERVED = ["global", "homes", "printers", "print$"];
const SYSTEM_ACCOUNTS = ["root", "nobody", "daemon"];

/** C0 and C1 control characters, DEL included. */
function hasControl(text: string): boolean {
  return [...text].some((c) => {
    const code = c.codePointAt(0) ?? 0;
    return code < 0x20 || (code >= 0x7f && code <= 0x9f);
  });
}

/** Users typed as a list separated by commas or spaces, without repeats. */
export function parseUsers(text: string): string[] {
  return [...new Set(text.split(/[\s,]+/).filter(Boolean))];
}

/** Drops surrounding spaces and slashes: the files root is `/` to the owner, `""` to the API. */
export function normalizePath(text: string): string {
  return text.trim().replace(/^\/+|\/+$/g, "");
}

/** Problem with a share or destination name, or null. Names are unique without case. */
export function nameProblem(name: string, taken: readonly string[]): MessageKey | null {
  const trimmed = name.trim();
  if (trimmed === "" || trimmed.length > 32) return "settings.sharing.error.nameLength";
  if (!/^[A-Za-z0-9 _-]+$/.test(trimmed)) return "settings.sharing.error.nameChars";
  if (RESERVED.includes(trimmed.toLowerCase())) return "settings.sharing.error.nameReserved";
  if (taken.some((t) => t.toLowerCase() === trimmed.toLowerCase())) return "settings.sharing.error.nameTaken";
  return null;
}

/** Problem with a folder relative to the files root, or null. `allowRoot` = `""` accepted. */
export function pathProblem(path: string, allowRoot = true): MessageKey | null {
  const clean = normalizePath(path);
  if (clean === "") return allowRoot ? null : "settings.sharing.error.pathRoot";
  // Characters Samba's config cannot carry safely, plus control characters.
  if (hasControl(clean) || /[%\\"]/.test(clean)) return "settings.sharing.error.pathChars";
  const segments = clean.split("/");
  if (segments.some((s) => s === "" || s === "." || s === ".." || s !== s.trim())) return "settings.sharing.error.pathSegments";
  return null;
}

/** Problem with the user list, or null. Without guest access somebody must be allowed in. */
export function usersProblem(users: readonly string[], guestAccess: boolean): MessageKey | null {
  if (!guestAccess && users.length === 0) return "settings.sharing.error.usersRequired";
  if (users.some((u) => !/^[A-Za-z0-9]/.test(u) || SYSTEM_ACCOUNTS.includes(u))) return "settings.sharing.error.userInvalid";
  return null;
}

export function validateShare(form: ShareForm, taken: readonly string[]): FormErrors {
  const errors: FormErrors = {};
  const name = nameProblem(form.name, taken);
  const path = pathProblem(form.path);
  const users = usersProblem(parseUsers(form.users), form.guestAccess);
  if (name) errors.name = name;
  if (path) errors.path = path;
  if (users) errors.users = users;
  return errors;
}

/** Share password: 8 to 127 characters, no control characters, typed the same twice. */
export function smbPasswordProblem(password: string, repeat: string): MessageKey | null {
  const length = [...password].length;
  if (length < 8 || length > 127) return "settings.sharing.error.passwordLength";
  if (hasControl(password)) return "settings.sharing.error.passwordChars";
  return password === repeat ? null : "settings.sharing.error.passwordMismatch";
}

export function emptyForm(currentUser: string | null): ShareForm {
  return { name: "", path: "", readOnly: false, guestAccess: false, users: currentUser ?? "" };
}

export function formFromShare(share: ShareDto): ShareForm {
  return { name: share.name, path: share.path, readOnly: share.readOnly, guestAccess: share.guestAccess, users: share.users.join(", ") };
}

export function requestFromForm(form: ShareForm): CreateShareRequest {
  return {
    name: form.name.trim(),
    path: normalizePath(form.path),
    readOnly: form.readOnly,
    guestAccess: form.guestAccess,
    users: parseUsers(form.users),
  };
}
