import type { CSSProperties, ReactNode } from "react";
import { cx } from "../../lib/cx";
import styles from "./SplitView.module.css";

export type SplitViewProps = {
  /** The navigation column, normally a Sidebar. */
  sidebar: ReactNode;
  /** Whether the sidebar shows. On narrow windows the app toggles it; on wide ones keep it true. */
  sidebarVisible?: boolean;
  /** Width of the sidebar column in px. */
  sidebarWidth?: number;
  children: ReactNode;
  className?: string;
};

/**
 * The two-pane body of most apps: a sidebar on the window's glass and an inset rounded panel
 * with the content. When the window is narrower than 640 px the sidebar overlays the panel
 * instead of pushing it (container query, so it follows the window, not the screen).
 */
export function SplitView({ sidebar, sidebarVisible = true, sidebarWidth = 240, children, className }: SplitViewProps) {
  return (
    <div className={cx(styles.split, className)} style={{ "--sidebar-w": `${sidebarWidth}px` } as CSSProperties}>
      <div className={styles.sidebar} hidden={!sidebarVisible}>
        {sidebar}
      </div>
      <main className={cx(styles.panel, "sq")}>{children}</main>
    </div>
  );
}
