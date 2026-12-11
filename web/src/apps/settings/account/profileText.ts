import type { ProfileDto } from "@/api/generated/ProfileDto";

/** The name to show: the display name, or the login name without one. */
export function shownName(profile: Pick<ProfileDto, "username" | "displayName">): string {
  return profile.displayName?.trim() || profile.username;
}

/** Up to two letters for an avatar without a picture: first and last word ("Lucas Romano" → "LR"). */
export function initials(name: string): string {
  const words = name.trim().split(/[\s._-]+/u).filter(Boolean);
  const first = words[0] ?? "";
  const last = words.length > 1 ? (words.at(-1) ?? "") : "";
  const letters = [...first].slice(0, last ? 1 : 2).join("") + [...last].slice(0, 1).join("");
  return letters.toLocaleUpperCase() || "?";
}
