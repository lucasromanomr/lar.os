import type { MessageKey } from "@/i18n";

/** Which field a setup problem belongs to, so the message shows under it. */
export type SetupProblem = { field: "username" | "password" | "confirm"; key: MessageKey };

/**
 * The server's rules for the first account (`Username` and `Password` in the domain), checked
 * before sending so the form can say what to fix: 3 to 32 characters of a-z, 0-9, `_`, `.` or `-`
 * after trimming and lowercasing; a password of at least 8 characters; both passwords equal.
 */
export function setupProblem(username: string, password: string, confirm: string): SetupProblem | null {
  const name = username.trim().toLowerCase();
  const length = [...name].length;
  if (length < 3 || length > 32) return { field: "username", key: "auth.error.usernameLength" };
  if (!/^[a-z0-9_.-]+$/.test(name)) return { field: "username", key: "auth.error.usernameChars" };
  if ([...password].length < 8) return { field: "password", key: "auth.error.passwordShort" };
  if (password !== confirm) return { field: "confirm", key: "auth.error.mismatch" };
  return null;
}
