// The name and icon the user gives an app: checks and the patch that saves them.
import type { AppSettingsPatch } from "@/api/appJobs";
import type { MessageKey } from "@/i18n";

/** The fields as typed; empty means the app's own. */
export type GeneralDraft = { displayName: string; iconUrl: string };

/** The draft for saved values. */
export function generalDraft(displayName: string | null, iconUrl: string | null): GeneralDraft {
  return { displayName: displayName ?? "", iconUrl: iconUrl ?? "" };
}

/** Mirrors the server: 1 to 64 characters once trimmed (empty keeps the app's own). */
export function nameError(name: string): MessageKey | null {
  return [...name.trim()].length > 64 ? "installed.advanced.error.name" : null;
}

/** Mirrors the server: an `http(s)` link or a path starting with `/` (empty keeps the app's own). */
export function iconError(icon: string): MessageKey | null {
  const text = icon.trim();
  if (text === "") return null;
  const shape = text.startsWith("https://") || text.startsWith("http://") || (text.startsWith("/") && !text.startsWith("//"));
  return shape && text.length <= 2048 && !/\s/.test(text) ? null : "installed.advanced.error.icon";
}

/** Only the changed fields; an empty field becomes `null` (back to the app's own). */
export function generalPatch(saved: GeneralDraft, draft: GeneralDraft): AppSettingsPatch {
  const value = (text: string) => (text.trim() === "" ? null : text.trim());
  const patch: AppSettingsPatch = {};
  if (value(draft.displayName) !== value(saved.displayName)) patch.displayName = value(draft.displayName);
  if (value(draft.iconUrl) !== value(saved.iconUrl)) patch.iconUrl = value(draft.iconUrl);
  return patch;
}
