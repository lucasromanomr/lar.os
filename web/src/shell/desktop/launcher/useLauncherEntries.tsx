import { visibleApps } from "@/apps/registry";
import { serverUrl } from "@/lib/serverUrl/serverAddresses";
import { LinkPicture } from "../../common/links/LinkPicture";
import { useLinks } from "../../common/links/linksStore";
import { useAppIcons } from "../../common/presence/useAppIcons";
import { INSTALLED } from "../dock/dockStore";
import { type DockEntry, useDockEntries } from "../dock/useDockEntries";

/** One launcher tile; `link` marks a link shortcut, which has no Dock or desk choices. */
export type LauncherEntry = DockEntry & { link?: true };

/**
 * Everything the launcher lists, whether or not it is on the desk or in the Dock: system
 * apps, then installed apps (from the Store, other sources or migrated, ones still installing
 * too), then links, each group sorted by name.
 */
export function useLauncherEntries(size: number): LauncherEntry[] {
  const installed = useAppIcons() ?? [];
  const { links } = useLinks();
  const ids = [...visibleApps().map((app) => app.id), ...installed.map((icon) => `${INSTALLED}${icon.appId}`)];
  const apps = useDockEntries(ids, size);
  const byName = (a: LauncherEntry, b: LauncherEntry) => a.title.localeCompare(b.title);
  const system = apps.filter((entry) => !entry.id.startsWith(INSTALLED));
  const mine = apps.filter((entry) => entry.id.startsWith(INSTALLED)).sort(byName);
  const shortcuts: LauncherEntry[] = links
    .map((link) => ({
      id: `link:${link.id}`,
      title: link.title,
      picture: <LinkPicture link={link} size={size} />,
      open: () => void window.open(serverUrl(link.url), "_blank", "noopener,noreferrer"),
      link: true as const,
    }))
    .sort(byName);
  return [...system, ...mine, ...shortcuts];
}
