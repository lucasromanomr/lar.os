import { Ellipsis, FolderOpen, Pencil, Plus, Trash2 } from "@/design/icons";
import type { ShareDto } from "@/api/generated/ShareDto";
import { AppIcon, Button, IconButton, ListGroup, ListRow, Menu } from "@/design";
import { t } from "@/i18n";
import styles from "./Sharing.module.css";

type Props = { shares: readonly ShareDto[]; onAdd: () => void; onEdit: (share: ShareDto) => void; onDelete: (share: ShareDto) => void };

function subtitle(share: ShareDto): string {
  const access = share.readOnly ? t("settings.sharing.readOnly") : t("settings.sharing.readWrite");
  const who = share.guestAccess ? t("settings.sharing.guestsAllowed") : share.users.join(", ");
  return [`/${share.path}`, access, who].filter(Boolean).join(" · ");
}

/** The shared folders, each with edit and delete. */
export function SharesGroup({ shares, onAdd, onEdit, onDelete }: Props) {
  const title = (
    <span className={styles.groupTitle}>
      {t("settings.sharing.shares")}
      <Button size="sm" variant="plain" icon={<Plus aria-hidden="true" />} onClick={onAdd}>{t("settings.sharing.add")}</Button>
    </span>
  );
  return (
    <ListGroup anchor="settings.sharing.shares" title={title} footer={shares.length === 0 ? t("settings.sharing.empty") : t("settings.sharing.footer")}>
      {shares.map((share) => (
        <ListRow
          key={share.id}
          leading={<AppIcon icon={FolderOpen} tone="cyan" size={30} />}
          title={share.name}
          subtitle={subtitle(share)}
          onClick={() => onEdit(share)}
          trailing={
            <Menu
              align="end"
              items={[
                { label: t("settings.sharing.edit"), icon: <Pencil aria-hidden="true" />, onSelect: () => onEdit(share) },
                { label: t("settings.sharing.delete"), icon: <Trash2 aria-hidden="true" />, danger: true, onSelect: () => onDelete(share) },
              ]}
              trigger={
                <IconButton label={t("settings.sharing.actions", { name: share.name })} size="sm" variant="ghost">
                  <Ellipsis aria-hidden="true" />
                </IconButton>
              }
            />
          }
        />
      ))}
    </ListGroup>
  );
}
