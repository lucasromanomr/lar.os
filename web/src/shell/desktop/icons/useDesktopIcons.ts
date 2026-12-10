import { useMemo } from "react";
import { type AppIconEntry, useAppIcons } from "../../common/presence/useAppIcons";
import { type Bounds, desktopReserve } from "../../wm/geometry";
import { setPart, useLayout } from "../layoutStore";
import { type Cell, type Point, cellToPoint, dropIcon, firstCells, gridFor, placeIcons } from "./grid";

export type PlacedApp = AppIconEntry & { id: string; cell: Cell };

const iconId = (appId: string) => `app:${appId}`;

/**
 * Installed apps as desktop icons, plus a ghost for every app being installed (it keeps its
 * cell once installed): the list follows app events, positions come from the server and every
 * drop is saved back.
 */
export function useDesktopIcons(bounds: Bounds | null, linkCount: number) {
  const entries = useAppIcons();
  const layout = useLayout();

  // The workspace ends above the Dock (84 px); the grid is measured on the whole desktop.
  const grid = useMemo(() => (bounds ? gridFor(bounds.width - desktopReserve(bounds).right, bounds.height + 84) : null), [bounds]);
  const reserved = useMemo(() => (grid ? firstCells(linkCount + 1, grid) : []), [grid, linkCount]); // links + the add tile
  const saved = useMemo(() => layout ?? new Map<string, Point>(), [layout]);
  const placed = useMemo(() => {
    // Wait for the saved layout too, or every icon would first jump to a default cell.
    if (!grid || !entries || !layout) return new Map<string, Cell>();
    return placeIcons(entries.map((entry) => iconId(entry.appId)), saved, reserved, grid);
  }, [grid, entries, layout, saved, reserved]);

  const icons: PlacedApp[] = (entries ?? []).flatMap((entry) => {
    const cell = placed.get(iconId(entry.appId));
    return cell ? [{ ...entry, id: iconId(entry.appId), cell }] : [];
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
