// Results the global search asks the server for: Store apps and files. Pure mapping from the
// API's answers to commands, so the rules are tested without a server.

import type { EntryDto } from "@/api/generated/EntryDto";
import type { StoreAppSummaryDto } from "@/api/apps";
import { openFilesAt, parentOf } from "@/apps/files/openFilesAt";
import { openStoreApp } from "@/apps/store/openStoreApp";
import { File, Folder, ShoppingBag } from "@/design/icons";
import { t } from "@/i18n";
import type { Command } from "./commands";

/** At most this many rows per server group, so local results stay in view. */
export const REMOTE_LIMIT = 5;

/** The shortest search the server accepts (the files search needs two characters). */
export const MIN_REMOTE_CHARS = 2;

/** Whether `query` is long enough to ask the server. */
export function searchesServer(query: string): boolean {
  return query.trim().length >= MIN_REMOTE_CHARS;
}

/** Store apps not installed yet; each opens its Store page. */
export function storeCommands(apps: readonly StoreAppSummaryDto[], installed: ReadonlySet<string>, open = openStoreApp): Command[] {
  return apps
    .filter((app) => !installed.has(app.id))
    .slice(0, REMOTE_LIMIT)
    .map((app) => ({
      id: `store:${app.storeId}:${app.id}`,
      kind: "store",
      title: app.name,
      subtitle: app.tagline,
      icon: ShoppingBag,
      tone: "blue",
      src: app.icon,
      run: () => open(app.id),
    }));
}

/** Files and folders; a folder opens in Files, a file opens the folder that holds it, selected. */
export function fileCommands(entries: readonly EntryDto[], open = openFilesAt): Command[] {
  return entries.slice(0, REMOTE_LIMIT).map((entry) => {
    const folder = entry.kind === "dir";
    const parent = parentOf(entry.path);
    return {
      id: `file:${entry.path}`,
      kind: folder ? "folder" : "file",
      title: entry.name,
      subtitle: parent ? `/${parent}` : t("files.home"),
      icon: folder ? Folder : File,
      tone: folder ? "blue" : "graphite",
      run: () => (folder ? open(entry.path) : open(parent, entry.path)),
    };
  });
}
