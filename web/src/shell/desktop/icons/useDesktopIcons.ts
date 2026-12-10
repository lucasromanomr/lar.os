import { useMemo, useState } from "react";
import { type AppDto, appsApi } from "@/api/apps";
import { desktopApi } from "@/api/desktop";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAsync } from "@/lib/useAsync";
import { type Bounds, desktopReserve } from "../../wm/geometry";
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
  const layout = useAsync("desktop:layout", desktopApi.layout);
  const [moved, setMoved] = useState<Map<string, Point> | null>(null);

  // The workspace ends above the Dock (84 px); the grid is measured on the whole desktop.
  const grid = useMemo(() => (bounds ? gridFor(bounds.width - desktopReserve(bounds).right, bounds.height + 84) : null), [bounds]);
  const reserved = useMemo(() => (grid ? firstCells(linkCount + 1, grid) : []), [grid, linkCount]); // links + the add tile
  const list = apps.data?.apps;
  const saved = useMemo(
    () => moved ?? new Map((layout.data?.items ?? []).map((item) => [item.id, { x: item.x, y: item.y }])),
    [moved, layout.data],
  );
  const placed = useMemo(() => {
    if (!grid || !list) return new Map<string, Cell>();
    return placeIcons(list.map(iconId), saved, reserved, grid);
  }, [grid, list, saved, reserved]);

  const icons: PlacedApp[] = (list ?? []).flatMap((app) => {
    const cell = placed.get(iconId(app));
    return cell ? [{ id: iconId(app), app, cell }] : [];
  });

  const drop = (id: string, point: Point) => {
    if (!grid) return;
    const next = dropIcon(id, point, placed, reserved, grid);
    const points = new Map([...next].map(([key, cell]) => [key, cellToPoint(cell)]));
    setMoved(points);
    const items = [...points].map(([key, p]) => ({ id: key, x: p.x, y: p.y }));
    // shortcut: a failed save keeps the new spot for this session only; the next drop retries.
    desktopApi.saveLayout({ items }).catch(() => undefined);
  };

  return { icons, drop };
}
