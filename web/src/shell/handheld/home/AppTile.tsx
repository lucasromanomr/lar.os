import { ExternalLink, Minus, Pencil } from "@/design/icons";
import type { AppManifest } from "@/apps/types";
import { AppIcon, ContextMenuArea, type MenuItem } from "@/design";
import { t } from "@/i18n";
import edit from "./HomeEdit.module.css";
import styles from "../Handheld.module.css";

type Props = {
  app: AppManifest;
  onOpen: (id: string, from?: HTMLElement) => void;
  /** The Dock: no name under the icon. */
  compact?: boolean;
  /** Editing the home screen: a tap does nothing (the icon is being moved) and `remove` shows as a badge. */
  editing?: boolean;
  onEditHome?: () => void;
  /** More entries for the long-press menu (Dock, remove), between Open and Edit Home Screen. */
  actions?: MenuItem[];
  /** The badge's action while editing: remove from the home screen or from the Dock. */
  remove?: { label: string; onRemove: () => void };
};

/** An app icon with its name; a long press offers Open, the given actions and Edit Home Screen. */
export function AppTile({ app, onOpen, compact = false, editing = false, onEditHome, actions = [], remove }: Props) {
  const name = t(app.titleKey);
  const button = (
    <button type="button" className={styles.gridApp} onClick={(event) => !editing && onOpen(app.id, event.currentTarget)} aria-label={name}>
      <AppIcon icon={app.icon} tone={app.tone} size="var(--tile-size)" />
      {!compact && <span className={styles.gridLabel}>{name}</span>}
    </button>
  );
  if (editing) {
    return (
      <div className={edit.tile}>
        {button}
        {remove && (
          <button type="button" className={edit.remove} aria-label={remove.label} onPointerDown={(e) => e.stopPropagation()} onClick={remove.onRemove}>
            <Minus aria-hidden="true" />
          </button>
        )}
      </div>
    );
  }
  if (!onEditHome) return button;
  return (
    <ContextMenuArea
      items={[
        { label: t("dock.open"), icon: <ExternalLink />, onSelect: () => onOpen(app.id) },
        ...actions,
        { kind: "separator" },
        { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
      ]}
    >
      {button}
    </ContextMenuArea>
  );
}
