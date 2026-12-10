import { ExternalLink, Pencil } from "@/design/icons";
import type { AppManifest } from "@/apps/types";
import { AppIcon, ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import styles from "../Handheld.module.css";

type Props = {
  app: AppManifest;
  onOpen: (id: string) => void;
  /** The Dock: no name under the icon, no menu. */
  compact?: boolean;
  /** Editing the home screen: a tap does nothing (the icon is being moved). */
  editing?: boolean;
  onEditHome?: () => void;
};

/** An app icon with its name; a long press offers Open and Edit Home Screen. */
export function AppTile({ app, onOpen, compact = false, editing = false, onEditHome }: Props) {
  const button = (
    <button type="button" className={styles.gridApp} onClick={() => !editing && onOpen(app.id)} aria-label={t(app.titleKey)}>
      <AppIcon icon={app.icon} tone={app.tone} size={compact ? 60 : 62} />
      {!compact && <span className={styles.gridLabel}>{t(app.titleKey)}</span>}
    </button>
  );
  if (editing || !onEditHome) return button;
  return (
    <ContextMenuArea
      items={[
        { label: t("dock.open"), icon: <ExternalLink />, onSelect: () => onOpen(app.id) },
        { label: t("home.editHome"), icon: <Pencil />, onSelect: onEditHome },
      ]}
    >
      {button}
    </ContextMenuArea>
  );
}
