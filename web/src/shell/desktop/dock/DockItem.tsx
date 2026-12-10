import type { AppManifest } from "@/apps/types";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import styles from "./Dock.module.css";

type Props = {
  app: AppManifest;
  running: boolean;
  active: boolean;
  onActivate: () => void;
  /** The menu's Show: brings the window up, never minimises it (unlike a click on the active app). */
  onShow: () => void;
  onClose: () => void;
};

/** One Dock icon: tooltip on hover, a bar under it while the app is open, menu on right-click. */
export function DockItem({ app, running, active, onActivate, onShow, onClose }: Props) {
  const title = t(app.titleKey);
  const items = running
    ? [{ label: t("dock.show"), onSelect: onShow }, { kind: "separator" as const }, { label: t("dock.quit"), onSelect: onClose }]
    : [{ label: t("dock.open"), onSelect: onActivate }];
  return (
    <li className={styles.item}>
      <ContextMenuArea items={items}>
        <button
          type="button"
          className={cx(styles.button, active && styles.active)}
          aria-label={running ? t("dock.running", { app: title }) : title}
          onClick={onActivate}
        >
          <AppIcon icon={app.icon} tone={app.tone} size={48} />
          <span className={styles.tooltip} aria-hidden="true">
            {title}
          </span>
        </button>
      </ContextMenuArea>
      {running && <span className={styles.indicator} aria-hidden="true" />}
    </li>
  );
}
