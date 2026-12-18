import { type CSSProperties, type RefObject, Suspense, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { appTitle } from "@/apps/registry";
import { AppHostContext } from "@/apps/host";
import type { AppManifest } from "@/apps/types";
import { Spinner, TitleSlotContext, cx } from "@/design";
import { t } from "@/i18n";
import { noteOpening, recoverFromStaleBuild } from "@/lib/staleBuild";
import { AppFailed } from "../../common/AppFailed";
import { Isolate } from "../../common/Isolate";
import type { Bounds } from "../../wm/geometry";
import type { Tile } from "../../wm/overview";
import type { DragPreview } from "../../wm/snapBar";
import type { Win } from "../../wm/windows";
import type { WindowManager } from "../useWindowManager";
import { stopFlight } from "./frameMotion";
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
  onPreview: (preview: DragPreview | null) => void;
  /** Set while Mission Control shows: the window is shrunk into this tile and only picks. */
  tile?: Tile;
  /** Animate moves (entering or leaving Mission Control). */
  gliding?: boolean;
  /** Picks this window's tile; gets the window element so focus can move into it. */
  onPick?: (element: HTMLElement | null) => void;
};

/** One app window: glass frame, title bar, resize handles and the app itself. */
export function Window({ win, app, wm, bounds, focused, workspace, onPreview, tile, gliding, onPick }: Props) {
  const titleId = useId();
  const leaving = wm.leaving.get(win.id);
  const ref = useRef<HTMLElement>(null);
  const onDragStart = useWindowDrag({ win, wm, bounds, workspace, onPreview });
  const { close } = wm;
  const host = useMemo(() => ({ layout: "window" as const, close: () => close(win.id) }), [close, win.id]);
  // Changing the snap preview need not render the contents of every open app.
  const { Component } = app;
  const content = useMemo(() => <Component />, [Component]);
  const [slot, setSlot] = useState<HTMLDivElement | null>(null);

  // Once hidden, release any filled animation and its composited layer.
  useLayoutEffect(() => {
    if (win.minimized && ref.current) stopFlight(ref.current);
  }, [win.minimized]);

  // Move keyboard focus into a window when it comes to the front.
  useEffect(() => noteOpening(app.id), [app.id]);
  useEffect(() => {
    if (focused && !ref.current?.contains(document.activeElement)) ref.current?.focus();
  }, [focused]);

  const { x, y, w, h } = win.rect;
  const translate = tile ? `${tile.rect.x}px ${tile.rect.y}px` : `${x}px ${y}px`;
  return (
    <section
      ref={ref}
      className={cx(styles.window, "sq", focused && styles.focused, gliding && styles.gliding)}
      style={{ translate, transform: tile ? `scale(${tile.scale})` : undefined, width: w, height: h, zIndex: win.z, "--tile-scale": tile?.scale } as CSSProperties}
      role="dialog"
      aria-labelledby={titleId}
      tabIndex={-1}
      hidden={win.minimized}
      inert={Boolean(leaving)}
      data-window={win.id}
      data-zone={win.zone ?? undefined}
      data-leaving={leaving}
      onAnimationEnd={(event) => {
        // The entry's end can still be queued when someone immediately presses Close.
        if (leaving === "close" && event.target === event.currentTarget && event.animationName === styles.close) wm.settle(win.id);
      }}
      // Keyboard focus raises a window too, so the front window is the one being used. A tile is
      // only raised once it is picked.
      onPointerDownCapture={tile ? undefined : () => wm.focus(win.id)}
      onFocusCapture={tile ? undefined : () => wm.focus(win.id)}
    >
      {tile && (
        <button type="button" className={styles.pick} aria-label={appTitle(app)} onClick={() => onPick?.(ref.current)} />
      )}
      <TitleBar
        inert={Boolean(tile)}
        app={app}
        titleId={titleId}
        maximized={win.zone === "maximize"}
        zone={win.zone}
        onDragStart={onDragStart}
        onMinimize={() => wm.minimize(win.id)}
        onToggleMaximize={() => wm.toggleMaximize(win.id)}
        onClose={() => wm.close(win.id)}
        onSnap={(zone) => wm.snap(win.id, zone)}
        onRestore={() => wm.unsnap(win.id)}
        onSlot={setSlot}
      />
      <div className={styles.body} inert={Boolean(tile)}>
        <AppHostContext value={host}>
          <TitleSlotContext value={slot}>
          <Isolate name={app.id} fallback={<AppFailed />} onError={recoverFromStaleBuild}>
            <Suspense fallback={<Spinner label={t("common.loading")} className={styles.loading} />}>
              {content}
            </Suspense>
          </Isolate>
          </TitleSlotContext>
        </AppHostContext>
      </div>
      {win.zone !== "maximize" && !tile && <ResizeHandles win={win} wm={wm} bounds={bounds} />}
    </section>
  );
}
