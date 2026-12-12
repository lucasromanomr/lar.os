import { useMemo, useRef } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { useIconScale } from "@/design";
import { Isolate } from "../common/Isolate";
import { DesktopIcons } from "./icons/DesktopIcons";
import { ADD_LINK_CELL, cellBounds, coveredCells, gridFor } from "./icons/grid";
import { useDesktopIcons } from "./icons/useDesktopIcons";
import { useLayout } from "./layoutStore";
import { DesktopLinks } from "./links/DesktopLinks";
import { useWorkspaceBounds } from "./useWorkspaceBounds";
import { Widgets } from "./widgets/Widgets";
import { placedOf, widgetSpots } from "./widgets/widgetLayout";
import { useDesktopWidgets } from "./widgets/widgetStore";
import styles from "./Desktop.module.css";

type Props = { links: readonly Link[]; summary: SystemSummaryDto | null };

/** One desktop surface for app icons, links and widgets above the Dock. */
export function DesktopItems({ links, summary }: Props) {
  const surface = useRef<HTMLDivElement>(null);
  const bounds = useWorkspaceBounds(surface);
  const layout = useLayout();
  const scale = useIconScale();
  const widgets = useDesktopWidgets();
  const placement = useMemo(() => {
    const grid = gridFor(bounds?.width ?? 0, bounds?.height ?? 0, scale);
    const showTile = grid.cols > 0 && grid.rows > 0;
    const addTile = showTile ? [cellBounds(ADD_LINK_CELL, scale)] : [];
    // Widgets need more than one icon cell. Fit them first, then use the remaining cells for icons.
    const spots = bounds && layout ? widgetSpots(widgets.map(placedOf), layout, bounds.width, bounds.height, addTile) : [];
    const reserved = coveredCells(grid, scale, [
      ...addTile,
      ...spots.map(({ spot, size }) => ({ ...spot, ...size })),
    ]);
    return { grid, showTile, addTile, spots, reserved };
  }, [bounds, layout, scale, widgets]);
  const icons = useDesktopIcons(links, layout, placement.grid, scale, placement.reserved);
  const iconBounds = [...placement.addTile, ...icons.icons.map(({ cell }) => cellBounds(cell, scale))];

  return (
    <div ref={surface} className={styles.items}>
      <Isolate name="links">
        <DesktopLinks showTile={placement.showTile} />
      </Isolate>
      <Isolate name="icons">
        <DesktopIcons {...icons} />
      </Isolate>
      <Isolate name="widgets">
        <Widgets bounds={bounds} spots={placement.spots} iconBounds={iconBounds} widgets={widgets} summary={summary} />
      </Isolate>
    </div>
  );
}
