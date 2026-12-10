import { Ellipsis, FolderSync } from "@/design/icons";
import type { RemoteMountDto } from "@/api/generated/RemoteMountDto";
import { AppIcon, Badge, Button, IconButton, ListRow, Menu } from "@/design";
import { t } from "@/i18n";
import { mountAddress, mountStateTone } from "./mountState";
import styles from "./Storage.module.css";

export type RemoteMountRowProps = {
  mount: RemoteMountDto;
  busy: boolean;
  onToggle: () => void;
  onEdit: () => void;
  onDelete: () => void;
};

function detail(mount: RemoteMountDto): string {
  if (mount.state === "helperMissing") return t("settings.storage.remote.helperMissing", { pkg: mount.missingPackage ?? "" });
  if (mount.state === "error") return t("settings.storage.remote.failed");
  return mount.mountPoint ?? mountAddress(mount);
}

/** One network location: address, state, Mount / Unmount and a menu with Edit and Delete. */
export function RemoteMountRow({ mount, busy, onToggle, onEdit, onDelete }: RemoteMountRowProps) {
  const mounted = mount.state === "mounted";
  return (
    <ListRow
      leading={<AppIcon icon={FolderSync} tone={mount.kind === "smb" ? "cyan" : "teal"} size={30} />}
      title={mount.name}
      subtitle={<span className={mount.state === "error" || mount.state === "helperMissing" ? styles.warningText : undefined}>{`${mount.kind.toUpperCase()} · ${detail(mount)}`}</span>}
      trailing={
        <>
          <Badge tone={mountStateTone(mount.state)} dot>{t(`settings.storage.remote.state.${mount.state}`)}</Badge>
          <Button size="sm" disabled={busy || mount.state === "helperMissing"} onClick={onToggle}>
            {t(mounted ? "settings.storage.remote.unmount" : "settings.storage.remote.mount")}
          </Button>
          <Menu align="end" trigger={<IconButton size="sm" variant="ghost" label={t("settings.storage.remote.more", { name: mount.name })}><Ellipsis aria-hidden="true" /></IconButton>}
            items={[
              { label: t("settings.storage.remote.edit"), onSelect: onEdit },
              { label: t("settings.storage.remote.delete"), danger: true, onSelect: onDelete },
            ]} />
        </>
      }
    />
  );
}
