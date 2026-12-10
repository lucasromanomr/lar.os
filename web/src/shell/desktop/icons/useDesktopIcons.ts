import { useMemo } from "react";
import { type AppDto, appsApi } from "@/api/apps";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAsync } from "@/lib/useAsync";
import { type Bounds, desktopReserve } from "../../wm/geometry";
import { setPart, useLayout } from "../layoutStore";
import { type Cell, type Point, cellToPoint, dropIcon, firstCells, gridFor, placeIcons } from "./grid";

export type PlacedApp = { id: string; app: AppDto; cell: Cell };

const iconId = (app: AppDto) => `app:${app.id}`;

/**
 * Installed apps as desktop icons: the list follows app events (an install adds an icon at
 * once), positions come from the server and every drop is saved back.
 */
export function useDesktopIcons(bounds: Bounds | null, linkCount: number) {
  const apps = useAsync("desktop:apps", appsApi.overview);
  useReloadOnAppChanges(apps.reload);
  const layout = useLayout();

  // The workspace ends above the Dock (84 px); the grid is measured on the whole desktop.
  const grid = useMemo(() => (bounds ? gridFor(bounds.width - desktopReserve(bounds).right, bounds.height + 84) : null), [bounds]);
  const reserved = useMemo(() => (grid ? firstCells(linkCount + 1, grid) : []), [grid, linkCount]); // links + the add tile
  const list = apps.data?.apps;
  const saved = useMemo(() => layout ?? new Map<string, Point>(), [layout]);
  const placed = useMemo(() => {
    // Wait for the saved layout too, or every icon would first jump to a default cell.
    if (!grid || !list || !layout) return new Map<string, Cell>();
    return placeIcons(list.map(iconId), saved, reserved, grid);
  }, [grid, list, layout, saved, reserved]);

  const icons: PlacedApp[] = (list ?? []).flatMap((app) => {
    const cell = placed.get(iconId(app));
    return cell ? [{ id: iconId(app), app, cell }] : [];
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
