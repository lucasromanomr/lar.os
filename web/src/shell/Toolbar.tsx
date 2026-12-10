import type { PointerEvent, ReactNode } from "react";
import { useWindow } from "./context";

type Props = {
  /** Window title, shown in the toolbar (leading, like a macOS unified toolbar). */
  title?: ReactNode;
  subtitle?: ReactNode;
  /** Centre the title (classic title bar) instead of leading it. */
  centered?: boolean;
  /** Leave room for the traffic lights on the left (false when a sidebar holds them). */
  inset?: boolean;
  className?: string;
  children?: ReactNode;
};

const INTERACTIVE = "button, input, select, textarea, a, [role='button'], [role='tab'], [data-no-drag]";

/**
 * The unified title bar + toolbar of a window: its empty space drags the window and a
 * double-click zooms it. Renders nothing on handheld, where the nav bar takes its place.
 */
export function Toolbar({ title, subtitle, centered = false, inset = true, className = "", children }: Props) {
  const win = useWindow();
  if (win.mode === "handheld") return null;

  const fromBackground = (event: PointerEvent<HTMLElement> | React.MouseEvent<HTMLElement>) =>
    !(event.target as HTMLElement).closest(INTERACTIVE);

  return (
    <header
      className={`toolbar${inset ? " is-inset" : ""}${centered ? " is-centered" : ""} ${className}`}
      onPointerDown={(e) => fromBackground(e) && win.beginDrag(e)}
      onDoubleClick={(e) => fromBackground(e) && win.toggleZoom()}
    >
      {title !== undefined && (
        <div className="toolbar-title">
          <h2>{title}</h2>
          {subtitle && <p>{subtitle}</p>}
        </div>
      )}
      {children}
    </header>
  );
}

/** Pushes the following toolbar items to the trailing edge. */
export function ToolbarSpacer() {
  return <span className="toolbar-spacer" />;
}
