import { type CSSProperties, type MouseEvent, type ReactNode, useRef } from "react";
import { createPortal } from "react-dom";
import { IconButton } from "../../components/IconButton/IconButton";
import { useElementWidth } from "../../hooks/useElementWidth";
import { useTitleSlot } from "../../hooks/titleSlot";
import { PanelLeft } from "../../icons";
import { cx } from "../../lib/cx";
import styles from "./SplitView.module.css";

/** At or below this width the sidebar floats over the panel (the container query in the CSS). */
const FLOATING_PX = 640;

export type SplitViewProps = {
  /** The navigation column, normally a Sidebar. */
  sidebar: ReactNode;
  /** Whether the sidebar shows. On narrow windows the app toggles it; on wide ones keep it true. */
  sidebarVisible?: boolean;
  /** Width of the sidebar column in px. */
  sidebarWidth?: number;
  /**
   * Hides the sidebar while it floats over a narrow window: called when the scrim beside it is
   * clicked or an entry (any button) in it is picked. Without it the floating sidebar stays put.
   */
  onDismiss?: () => void;
  /** Accessible name of the scrim that dismisses the floating sidebar. */
  dismissLabel?: string;
  /**
   * The button that collapses and brings back the sidebar (see `useSidebarOpen`). In a window
   * it sits in the title bar, next to the window controls, in the same spot open or collapsed.
   * Without a title bar (full screen) it sits at the top of the sidebar, and while the sidebar
   * is collapsed the app shows its own button to bring it back, usually in its header.
   */
  sidebarToggle?: { label: string; showLabel: string; onToggle: () => void };
  children: ReactNode;
  className?: string;
};

/**
 * The two-pane body of most apps: a sidebar on the window's glass and an inset rounded panel
 * with the content. When the window is narrower than 640 px the sidebar overlays the panel
 * instead of pushing it (container query, so it follows the window, not the screen).
 */
export function SplitView({ sidebar, sidebarVisible = true, sidebarWidth = 240, onDismiss, dismissLabel, sidebarToggle, children, className }: SplitViewProps) {
  const root = useRef<HTMLDivElement>(null);
  const width = useElementWidth(root);
  const slot = useTitleSlot();
  const floating = onDismiss !== undefined && sidebarVisible && width > 0 && width <= FLOATING_PX;
  // Clicks from the keyboard bubble too, so picking an entry with Enter or Space also dismisses.
  const dismissOnPick = (event: MouseEvent) => event.target instanceof Element && event.target.closest("button") && onDismiss?.();
  return (
    <div ref={root} className={cx(styles.split, className)} style={{ "--sidebar-w": `${sidebarWidth}px` } as CSSProperties}>
      {/* oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions -- listens to its buttons' clicks */}
      <div className={styles.sidebar} hidden={!sidebarVisible} onClick={floating ? dismissOnPick : undefined}>
        {sidebarToggle && !slot && (
          <div className={styles.sidebarBar}>
            <IconButton label={sidebarToggle.label} variant="ghost" pressed onClick={sidebarToggle.onToggle}>
              <PanelLeft aria-hidden="true" />
            </IconButton>
          </div>
        )}
        {sidebar}
      </div>
      <main className={cx(styles.panel, "sq")}>{children}</main>
      {sidebarToggle && slot && createPortal(
        <IconButton label={sidebarVisible ? sidebarToggle.label : sidebarToggle.showLabel} variant="ghost" size="window" pressed={sidebarVisible} onClick={sidebarToggle.onToggle}>
          <PanelLeft aria-hidden="true" />
        </IconButton>,
        slot,
      )}
      {floating && <button type="button" className={styles.scrim} aria-label={dismissLabel} onClick={onDismiss} />}
    </div>
  );
}
