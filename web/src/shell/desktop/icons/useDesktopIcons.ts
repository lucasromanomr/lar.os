import { useMemo } from "react";
import { useIconScale } from "@/design";
import type { Link } from "@/api/links";
import { visibleApps } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { type AppIconEntry, useAppIcons } from "../../common/presence/useAppIcons";
import { type Bounds, desktopReserve } from "../../wm/geometry";
import { INSTALLED } from "../dock/dockStore";
import { setPart, useLayout } from "../layoutStore";
import { onDesk, useDesk } from "./deskStore";
import { type Cell, type Point, cellToPoint, dropIcon, firstCells, gridFor, placeIcons, screenToPoint } from "./grid";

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
export function useDesktopIcons(bounds: Bounds | null, links: readonly Link[]) {
  const entries = useAppIcons();
  const desk = useDesk();
  const layout = useLayout();
  const scale = useIconScale();

  const shown = useMemo(() => {
    if (!entries) return null;
    const installed = entries.map((entry) => ({ deskId: `${INSTALLED}${entry.appId}`, entry }));
    const system = visibleApps().map((app) => ({ deskId: app.id, system: app }));
    const apps = [...system, ...installed].filter((item) => onDesk(desk, item.deskId)).map((item) => ({ ...item, id: layoutId(item.deskId) }));
    return [...links.map((link) => ({ id: linkId(link), deskId: linkId(link), link })), ...apps];
  }, [entries, desk, links]);

  // The workspace ends above the Dock (84 px); the grid is measured on the whole desktop.
  const grid = useMemo(() => (bounds ? gridFor(bounds.width - desktopReserve(bounds).right, bounds.height + 84, scale) : null), [bounds, scale]);
  const reserved = useMemo(() => (grid ? firstCells(1, grid) : []), [grid]); // the add-link tile
  const saved = useMemo(() => layout ?? new Map<string, Point>(), [layout]);
  const placed = useMemo(() => {
    // Wait for the saved layout too, or every icon would first jump to a default cell.
    if (!grid || !shown || !layout) return new Map<string, Cell>();
    return placeIcons(shown.map((item) => item.id), saved, reserved, grid);
  }, [grid, shown, layout, saved, reserved]);

  const icons = (shown ?? []).flatMap((item) => {
    const cell = placed.get(item.id);
    return cell ? [{ ...item, cell } as PlacedApp] : [];
  });

  /** The cell `id` would land in if dropped at `point` (on screen). */
  const target = (id: string, point: Point): Cell | null => (grid ? (dropIcon(id, screenToPoint(point, scale), placed, reserved, grid).get(id) ?? null) : null);

  const drop = (id: string, point: Point) => {
    if (!grid) return;
    const next = dropIcon(id, screenToPoint(point, scale), placed, reserved, grid);
    const points = [...next].map(([key, cell]) => [key, cellToPoint(cell)] as [string, Point]);
    setPart("app:", points.filter(([key]) => key.startsWith("app:")));
    setPart("link:", points.filter(([key]) => key.startsWith("link:")));
  };

  return { icons, target, drop, scale };
}
