import { findApp } from "@/apps/registry";
import { Archive, ArrowUpDown, Boxes, Folder, History, Palette, Search, ShieldCheck, ShoppingBag, Tag } from "@/design/icons";
import { visiblePages } from "../pages";

// Settings search and the page must offer exactly the same lessons for each role.
const TOPICS = [
  { id: "search", icon: Search, tone: "teal", label: "tutorials.search.open" },
  { id: "files", icon: Folder, tone: "blue", app: "files", label: "apps.files" },
  { id: "store", icon: ShoppingBag, tone: "blue", app: "store", label: "apps.store" },
  { id: "apps", icon: Boxes, tone: "indigo", app: "installed", label: "apps.installed" },
  { id: "tags", icon: Tag, tone: "graphite", app: "installed", label: "apps.installed" },
  { id: "folders", icon: ArrowUpDown, tone: "cyan", page: "files", label: "tutorials.fileSettings" },
  { id: "backup", icon: Archive, tone: "green", page: "backups", label: "settings.backups" },
  { id: "recovery", icon: History, tone: "teal", page: "backups", label: "settings.backups" },
  { id: "security", icon: ShieldCheck, tone: "orange", page: "account", label: "settings.account" },
  { id: "appearance", icon: Palette, tone: "purple", page: "appearance", label: "settings.appearance" },
] as const;

export type Topic = (typeof TOPICS)[number];

/** Lessons that lead to a screen available to the signed-in person. */
export function visibleTopics(pages = visiblePages()): Topic[] {
  return TOPICS.filter((topic) => {
    if ("app" in topic) return Boolean(findApp(topic.app));
    if ("page" in topic) return pages.some((page) => page.id === topic.page);
    return true;
  });
}

/** Matches the search anchor to the localized heading in the lesson. */
export function topicTitle(topic: Topic) {
  return `tutorials.${topic.id}.title` as const;
}
