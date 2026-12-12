import { useMemo } from "react";
import type { Link } from "@/api/links";
import { visibleApps } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { type AppIconEntry, useAppIcons } from "../../common/presence/useAppIcons";
import { INSTALLED } from "../dock/dockStore";
import { type Layout, moveItem } from "../layoutStore";
import { onDesk, useDesk } from "./deskStore";
import { type Cell, type Grid, type Point, cellToPoint, dropIcon, placeIcons, screenToPoint } from "./grid";

/**
 * An icon on the desktop: an installed app (`entry`), a system app (`system`) or a link shortcut
 * (`link`). `deskId` is its id in the Dock and desk stores (`link:<id>` for a link).
 */
export type PlacedApp = { id: string; deskId: string; cell: Cell } & (
  | { entry: AppIconEntry; system?: never; link?: never }
  | { system: AppManifest; entry?: never; link?: never }
  | { link: Link; entry?: never; system?: never }
);

/** Layout id of a link shortcut. */
export const linkId = (link: Link) => `link:${link.id}`;

/** Layout id of a desktop icon; system apps sit under `app:sys.` so the icons stay one layout part. */
export const layoutId = (deskId: string) => (deskId.startsWith(INSTALLED) ? `app:${deskId.slice(INSTALLED.length)}` : `app:sys.${deskId}`);

/**
 * The apps shown as desktop icons: every installed app (plus a ghost for each one being
 * installed, which keeps its cell once installed) unless taken off the desk, and the system apps
 * put on it, and the link shortcuts. Positions come from the server and every drop is saved back;
 * the first cell stays free for the tile that adds a link.
 */
export function useDesktopIcons(links: readonly Link[], layout: Layout | null, grid: Grid, scale: number, reserved: readonly Cell[]) {
  const entries = useAppIcons();
  const desk = useDesk();

  const shown = useMemo(() => {
    if (!entries) return null;
    const installed = entries.map((entry) => ({ deskId: `${INSTALLED}${entry.appId}`, entry }));
    const system = visibleApps().map((app) => ({ deskId: app.id, system: app }));
    const apps = [...system, ...installed].filter((item) => onDesk(desk, item.deskId)).map((item) => ({ ...item, id: layoutId(item.deskId) }));
    return [...links.map((link) => ({ id: linkId(link), deskId: linkId(link), link })), ...apps];
  }, [entries, desk, links]);

  const ids = useMemo(() => shown?.map((item) => item.id) ?? [], [shown]);
  // Wait for the saved layout, so icons do not jump from their defaults to stored positions.
  const placed = useMemo(() => layout ? placeIcons(ids, layout, reserved, grid) : new Map<string, Cell>(), [ids, layout, reserved, grid]);

  const icons = (shown ?? []).flatMap((item) => {
    const cell = placed.get(item.id);
    return cell ? [{ ...item, cell } as PlacedApp] : [];
  });

  /** The cell `id` would land in if dropped at `point` (on screen). */
  const target = (id: string, point: Point): Cell | null => dropIcon(id, screenToPoint(point, scale), placed, reserved, grid).get(id) ?? null;

  const drop = (id: string, point: Point) => {
    const cell = target(id, point);
    if (cell) moveItem(id, cellToPoint(cell), ids);
  };

  return { icons, target, drop, scale };
}
