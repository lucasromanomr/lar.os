import { ExternalLink, Pencil } from "@/design/icons";
import type { AppManifest } from "@/apps/types";
import { AppIcon, ContextMenuArea, cx } from "@/design";
import { t } from "@/i18n";
import { useReorder } from "./home/useReorder";
import edit from "./home/HomeEdit.module.css";
import styles from "./Handheld.module.css";

type Props = {
  apps: readonly AppManifest[];
  onOpen: (id: string) => void;
  label: string;
  /** The Dock row: no names, one line, no editing. */
  compact?: boolean;
  /** Editing the home screen: icons wiggle and drag to a new place; a tap does nothing. */
  editing?: boolean;
  onEditHome?: () => void;
  onMove?: (from: number, to: number) => void;
};

/** Grid of app icons with names. A long press offers Open and Edit Home Screen. */
export function AppGrid({ apps, onOpen, label, compact, editing = false, onEditHome, onMove }: Props) {
  const { dragging, begin } = useReorder((from, to) => onMove?.(from, to));
  const sortable = editing && onMove !== undefined;
  return (
    <ul className={cx(styles.grid, compact && styles.dockRow)} aria-label={label} data-sorting={dragging !== null || undefined}>
      {apps.map((app, index) => {
        const button = (
          <button type="button" className={styles.gridApp} onClick={() => !editing && onOpen(app.id)} aria-label={t(app.titleKey)}>
            <AppIcon icon={app.icon} tone={app.tone} size={compact ? 60 : 62} />
            {!compact && <span className={styles.gridLabel}>{t(app.titleKey)}</span>}
          </button>
        );
        return (
          <li key={app.id} className={cx(sortable && edit.wiggle, sortable && edit.icon, dragging === index && edit.lifted)} onPointerDown={sortable ? begin(index) : undefined}>
            {editing || !onEditHome ? (
              button
            ) : (
              <ContextMenuArea
                items={[
                  { label: t("dock.open"), icon: <ExternalLink />, onSelect: () => onOpen(app.id) },
                  { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
                ]}
              >
                {button}
              </ContextMenuArea>
            )}
          </li>
        );
      })}
    </ul>
  );
}
