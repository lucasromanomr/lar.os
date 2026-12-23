import { isAdmin } from "@/auth/currentUser";
import { t, type MessageKey } from "@/i18n";
import { SECTIONS, visiblePages } from "./pages";
import { SECTION_KEYS } from "./searchIndex";
import { topicTitle, visibleTopics } from "./tutorials/topics";

export type Destination = { pageId: string; anchor?: MessageKey };
export type Match = Destination & { title: string; pageTitle: string };

const related: Partial<Record<MessageKey, MessageKey[]>> = {
  "settings.account.security": ["settings.account.password.change", "settings.account.twoFactor", "settings.account.passkeys.title"],
  "settings.thisServer": ["settings.hostname", "about.version", "about.uptime"],
  "settings.remote.tunnel": ["settings.remote.tunnel.title", "settings.remote.tunnel.search"],
  "settings.hardware": ["monitor.memory", "settings.load"],
  "settings.appearance.iconSize": ["settings.appearance.iconSize.dock", "settings.appearance.iconSize.desktop"],
  "settings.appearance.desktop": ["settings.appearance.dockMagnification", "settings.appearance.reduceTransparency"],
  "settings.appearance.motion": ["settings.appearance.animations"],
};

function normalize(value: string): string {
  return value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();
}

/** Show pages first, then matching controls in sidebar order, then their guides. */
export function searchSettings(query: string): Match[] {
  const text = normalize(query);
  if (!text) return [];
  const words = text.split(/\s+/);
  const matches = (label: string) => words.every((word) => normalize(label).includes(word));
  const pages: Match[] = [];
  const groups: Match[] = [];
  const guides: Match[] = [];
  const available = visiblePages();
  for (const page of available) {
    const pageTitle = t(page.titleKey);
    const category = SECTIONS.find((s) => s.id === page.section);
    const path = category ? t(category.titleKey) + " " + pageTitle : pageTitle;
    const pageId = page.id;
    if (matches(path)) pages.push({ pageId, pageTitle, title: pageTitle });
    const tutorial = pageId === "tutorials";
    const sections = tutorial ? visibleTopics(available).map(topicTitle) : SECTION_KEYS[pageId] ?? [];
    for (const anchor of sections) {
      if (!isAdmin() && (anchor === "files.prefs.acceleration" || anchor === "files.prefs.search")) continue;
      const title = t(anchor);
      if (title === pageTitle) continue;
      // At least one word must match this group. A category alone should list pages once.
      const hit = [anchor, ...(related[anchor] ?? [])].map((key) => t(key)).find((name) =>
        words.some((word) => normalize(name).includes(word)) && matches(path + " " + name));
      if (hit) (tutorial ? guides : groups).push({ pageId, pageTitle, title: hit, anchor });
    }
  }
  return [...pages, ...groups, ...guides];
}
