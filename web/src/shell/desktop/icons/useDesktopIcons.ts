import { useMemo } from "react";
import { APPS } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { type AppIconEntry, useAppIcons } from "../../common/presence/useAppIcons";
import { type Bounds, desktopReserve } from "../../wm/geometry";
import { INSTALLED } from "../dock/dockStore";
import { setPart, useLayout } from "../layoutStore";
import { onDesk, useDesk } from "./deskStore";
import { type Cell, type Point, cellToPoint, dropIcon, firstCells, gridFor, placeIcons } from "./grid";

/** An icon on the desktop: an installed app (`entry`) or a system app (`system`). `deskId` is its id in the Dock and desk stores. */
export type PlacedApp = { id: string; deskId: string; cell: Cell } & ({ entry: AppIconEntry; system?: never } | { system: AppManifest; entry?: never });

/** Layout id of a desktop icon; system apps sit under `app:sys.` so the icons stay one layout part. */
export const layoutId = (deskId: string) => (deskId.startsWith(INSTALLED) ? `app:${deskId.slice(INSTALLED.length)}` : `app:sys.${deskId}`);

/**
 * The apps shown as desktop icons: every installed app (plus a ghost for each one being
 * installed, which keeps its cell once installed) unless taken off the desk, and the system apps
 * put on it. Positions come from the server and every drop is saved back.
 */
export function useDesktopIcons(bounds: Bounds | null, linkCount: number) {
  const entries = useAppIcons();
  const desk = useDesk();
  const layout = useLayout();

  const shown = useMemo(() => {
    if (!entries) return null;
    const installed = entries.map((entry) => ({ deskId: `${INSTALLED}${entry.appId}`, entry }));
    const system = APPS.map((app) => ({ deskId: app.id, system: app }));
    return [...system, ...installed].filter((item) => onDesk(desk, item.deskId)).map((item) => ({ ...item, id: layoutId(item.deskId) }));
  }, [entries, desk]);

  // The workspace ends above the Dock (84 px); the grid is measured on the whole desktop.
  const grid = useMemo(() => (bounds ? gridFor(bounds.width - desktopReserve(bounds).right, bounds.height + 84) : null), [bounds]);
  const reserved = useMemo(() => (grid ? firstCells(linkCount + 1, grid) : []), [grid, linkCount]); // links + the add tile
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

  /** The cell `id` would land in if dropped at `point`. */
  const target = (id: string, point: Point): Cell | null => (grid ? (dropIcon(id, point, placed, reserved, grid).get(id) ?? null) : null);

  const drop = (id: string, point: Point) => {
    if (!grid) return;
    const next = dropIcon(id, point, placed, reserved, grid);
    setPart("app:", [...next].map(([key, cell]) => [key, cellToPoint(cell)] as [string, Point]));
  };

  return { icons, target, drop };
}
