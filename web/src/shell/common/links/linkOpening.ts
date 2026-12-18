import type { Link } from "@/api/links";
import { currentUsername } from "@/auth/currentUser";

export const modes = ["tab", "window", "browser"] as const;
export type Opening = (typeof modes)[number];

type Shortcut = Pick<Link, "id" | "createdAt">;
const fallback = new Map<string, Opening>();

// Never persist destinations, titles or query parameters. A re-created shortcut gets a fresh key.
function key(link: Shortcut): string {
  return `lar.links.open.${encodeURIComponent(currentUsername() ?? "")}.${link.id}.${link.createdAt}`;
}

export function linkOpening(link?: Shortcut): Opening {
  if (!link) return "tab";
  const id = key(link);
  const memory = fallback.get(id);
  if (memory) return memory;
  try {
    const saved = localStorage.getItem(id);
    return saved === "window" || saved === "browser" ? saved : "tab";
  } catch {
    return "tab";
  }
}

/** Store the choice only after the server has accepted the edit for the current account. */
export function rememberOpening(link: Shortcut, mode: Opening): void {
  const id = key(link);
  try {
    if (mode === "tab") localStorage.removeItem(id);
    else localStorage.setItem(id, mode);
    fallback.delete(id);
  } catch {
    fallback.set(id, mode);
  }
}

export function resetOpenings(): void {
  fallback.clear();
}
