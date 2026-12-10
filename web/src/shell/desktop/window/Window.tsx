import { type RefObject, Suspense, useEffect, useId, useMemo, useRef } from "react";
import { AppHostContext } from "@/apps/host";
import type { AppManifest } from "@/apps/types";
import { Spinner, cx } from "@/design";
import { t } from "@/i18n";
import type { Bounds } from "../../wm/geometry";
import type { SnapZone } from "../../wm/snap";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import { ResizeHandles } from "./ResizeHandles";
import { TitleBar } from "./TitleBar";
import { useWindowDrag } from "./useWindowDrag";
import styles from "./Window.module.css";

type Props = {
  win: Win;
  app: AppManifest;
  wm: WindowManager;
  bounds: Bounds;
  focused: boolean;
  workspace: RefObject<HTMLElement | null>;
  onPreview: (zone: SnapZone | null) => void;
};

/** One app window: glass frame, title bar, resize handles and the app itself. */
export function Window({ win, app, wm, bounds, focused, workspace, onPreview }: Props) {
  const titleId = useId();
  const ref = useRef<HTMLElement>(null);
  const onDragStart = useWindowDrag({ win, wm, bounds, workspace, onPreview });
  const host = useMemo(() => ({ layout: "window" as const, close: () => wm.close(win.id) }), [wm, win.id]);

  // Move keyboard focus into a window when it comes to the front.
  useEffect(() => {
    if (focused && !ref.current?.contains(document.activeElement)) ref.current?.focus();
  }, [focused]);

  const { x, y, w, h } = win.rect;
  return (
    <section
      ref={ref}
      className={cx(styles.window, "sq", focused && styles.focused, win.zone && styles.snapped)}
      style={{ transform: `translate(${x}px, ${y}px)`, width: w, height: h, zIndex: win.z }}
      role="dialog"
      aria-labelledby={titleId}
      tabIndex={-1}
      hidden={win.minimized}
      data-window={win.id}
      onPointerDownCapture={() => wm.focus(win.id)}
    >
      <TitleBar
        app={app}
        titleId={titleId}
        maximized={win.zone === "maximize"}
        onDragStart={onDragStart}
        onMinimize={() => wm.minimize(win.id)}
        onToggleMaximize={() => wm.toggleMaximize(win.id)}
        onClose={() => wm.close(win.id)}
      />
      <div className={styles.body}>
        <AppHostContext value={host}>
          <Suspense fallback={<Spinner label={t("common.loading")} className={styles.loading} />}>
            <app.Component />
          </Suspense>
        </AppHostContext>
      </div>
      {win.zone !== "maximize" && <ResizeHandles win={win} wm={wm} />}
    </section>
  );
}
