import { Container, Cpu, FolderOpen, KeyRound, Network, ShieldAlert, ShieldCheck, Usb, type IconComponent } from "@/design/icons";
import type { PermissionsDto } from "@/api/appJobs";
import { t } from "@/i18n";
import { permissionLines, type PermissionKey } from "./permissions";
import styles from "./Install.module.css";

const ICONS: Record<PermissionKey, IconComponent> = {
  "apps.store.perm.privileged": ShieldAlert,
  "apps.store.perm.dockerSocket": Container,
  "apps.store.perm.hostNetwork": Network,
  "apps.store.perm.hostProcesses": Cpu,
  "apps.store.perm.systemPaths": FolderOpen,
  "apps.store.perm.devices": Usb,
  "apps.store.perm.capabilities": KeyRound,
  "apps.store.perm.securityOptions": ShieldAlert,
  "apps.store.perm.sharedFolders": FolderOpen,
  "apps.store.perm.isolated": ShieldCheck,
};

/** What the app may do on this server, powerful asks highlighted. */
export function PermissionList({ permissions }: { permissions: PermissionsDto }) {
  return (
    <ul className={styles.permissions} aria-label={t("apps.store.perm.title")}>
      {permissionLines(permissions).map((line) => {
        const Icon = ICONS[line.key];
        return (
          <li key={line.key} className={line.elevated ? styles.elevated : styles.permission}>
            <Icon aria-hidden="true" className={styles.permIcon} />
            <span>
              {t(line.key)}
              {line.detail && <span className={styles.detail}>{line.detail}</span>}
            </span>
          </li>
        );
      })}
    </ul>
  );
}
