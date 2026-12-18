import { Maximize2, Minimize2, Minus, X } from "@/design/icons";
import { appTitle } from "@/apps/registry";
import type { PointerEvent } from "react";
import type { AppManifest } from "@/apps/types";
import { AppIcon, IconButton } from "@/design";
import { t } from "@/i18n";
import type { SnapZone } from "../../wm/snap";
import { PositionMenu } from "./PositionMenu";
import styles from "./Window.module.css";

type Props = {
  app: AppManifest;
  titleId: string;
  maximized: boolean;
  /** The zone the window is snapped to, `null` when it floats. */
  zone: SnapZone | null;
  onDragStart: (event: PointerEvent<HTMLElement>) => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
  onSnap: (zone: SnapZone) => void;
  onRestore: () => void;
  /** Set in Mission Control, where only the tile picks. */
  inert?: boolean;
  /** Receives the element where the app may put a control next to the window's (TitleSlotContext). */
  onSlot?: (element: HTMLDivElement | null) => void;
};

/**
 * App icon and name on the left, round minimize / zoom / close buttons on the right, and just
 * before them a slot for the app's own control (the sidebar toggle).
 */
export function TitleBar({ app, titleId, maximized, zone, onDragStart, onMinimize, onToggleMaximize, onClose, onSnap, onRestore, inert, onSlot }: Props) {
  return (
    <header className={styles.titleBar} inert={inert} onPointerDown={onDragStart} onDoubleClick={onToggleMaximize}>
      <AppIcon icon={app.icon} tone={app.tone} size={22} src={app.iconSrc} />
      <h2 id={titleId} className={styles.title}>
        {appTitle(app)}
      </h2>
      <div ref={onSlot} className={styles.accessory}>
        {app.TitleAction && <app.TitleAction />}
      </div>
      <div className={styles.controls}>
        <PositionMenu zone={zone} onSnap={onSnap} onRestore={onRestore} />
        <IconButton label={t("window.minimize")} size="window" onClick={onMinimize}>
          <Minus aria-hidden="true" />
        </IconButton>
        <IconButton label={maximized ? t("window.restore") : t("window.maximize")} size="window" onClick={onToggleMaximize}>
          {maximized ? <Minimize2 aria-hidden="true" /> : <Maximize2 aria-hidden="true" />}
        </IconButton>
        <IconButton label={t("window.close")} size="window" onClick={onClose}>
          <X aria-hidden="true" />
        </IconButton>
      </div>
    </header>
  );
}
