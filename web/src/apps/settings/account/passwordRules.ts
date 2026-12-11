import type { MessageKey } from "@/i18n";

/** Same minimum as the server (`Password::MIN_CHARS`). */
export const MIN_PASSWORD_CHARS = 8;

/** The fields of the change-password form. */
export type PasswordForm = { current: string; next: string; repeat: string };

/** What is wrong with the form before sending it, or `null` when it can go. Counts characters, not bytes. */
export function passwordFormError(form: PasswordForm): MessageKey | null {
  if (!form.current) return "settings.account.password.needCurrent";
  if ([...form.next].length < MIN_PASSWORD_CHARS) return "settings.account.password.tooShort";
  if (form.next !== form.repeat) return "settings.account.password.mismatch";
  if (form.next === form.current) return "settings.account.password.same";
  return null;
}
