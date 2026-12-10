import { Cloud, Ellipsis } from "@/design/icons";
import type { CloudDrive } from "@/api/cloudDrives";
import { AppIcon, Badge, IconButton, ListRow, Menu, type MenuItem } from "@/design";
import { t } from "@/i18n";
import type { DriveActions } from "../../hooks/useDriveActions";
import { accessRevoked, driveFolder, stateTone } from "../../lib/cloudDrive";
import styles from "./Cloud.module.css";

export type DriveRowProps = { drive: CloudDrive; actions: DriveActions; onOpen: (path: string) => void };

/** What the row says under the name: the state, or what to do about it. */
export function driveSubtitle(drive: CloudDrive): string {
  if (drive.state === "helperMissing") return t("files.cloud.missing", { packages: drive.missingPackages.join(", ") });
  if (drive.state === "error") return t(accessRevoked(drive) ? "files.cloud.revoked" : "files.cloud.mountFailed");
  if (drive.state === "notConnected") return t("files.cloud.finishSignIn");
  const where = driveFolder(drive) ?? t("files.cloud.notMounted");
  return drive.readOnly ? `${where} · ${t("files.cloud.readOnly")}` : where;
}

function items(drive: CloudDrive, actions: DriveActions, folder: string | null, onOpen: (path: string) => void): MenuItem[] {
  const list: MenuItem[] = [];
  if (folder) list.push({ label: t("files.open"), onSelect: () => onOpen(folder) });
  if (drive.state === "connected" || drive.state === "error") list.push({ label: t("files.cloud.mount"), onSelect: () => void actions.mount(drive) });
  if (drive.state === "mounted") list.push({ label: t("files.cloud.unmount"), onSelect: () => void actions.unmount(drive) });
  list.push({ label: t("files.cloud.reconnect"), onSelect: () => void actions.reconnect(drive) });
  list.push({ kind: "separator" }, { label: t("files.cloud.remove"), danger: true, onSelect: () => actions.setDialog({ kind: "remove", drive }) });
  return list;
}

/** One Google Drive: state badge, a hint about what to do, and its actions in a menu. */
export function DriveRow({ drive, actions, onOpen }: DriveRowProps) {
  const folder = driveFolder(drive);
  return (
    <ListRow
      leading={<AppIcon icon={Cloud} tone={drive.state === "mounted" ? "blue" : "graphite"} size={28} />}
      title={drive.name}
      subtitle={driveSubtitle(drive)}
      onClick={folder ? () => onOpen(folder) : undefined}
      trailing={
        <>
          <span className={styles.badge}><Badge tone={stateTone(drive.state)} dot>{t(`files.cloud.state.${drive.state}`)}</Badge></span>
          <Menu align="end" items={items(drive, actions, folder, onOpen)}
            trigger={<IconButton label={t("files.cloud.actions", { name: drive.name })} size="sm" variant="ghost"><Ellipsis aria-hidden="true" /></IconButton>} />
        </>
      }
    />
  );
}
