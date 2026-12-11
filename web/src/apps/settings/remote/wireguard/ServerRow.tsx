import { ShieldCheck } from "@/design/icons";
import type { WireguardStatusDto } from "@/api/generated/WireguardStatusDto";
import { AppIcon, Badge, type BadgeTone, Button, ListRow, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "../Remote.module.css";

type Props = {
  data: WireguardStatusDto | null;
  busy: boolean;
  onInstall: () => void;
  onEdit: () => void;
  onSwitch: (on: boolean) => void;
};

/** What the badge says: not installed, not set up, on, or off. */
function badge(data: WireguardStatusDto): { tone: BadgeTone; label: MessageKey } {
  if (!data.toolsInstalled) return { tone: "warning", label: "settings.remote.wireguard.notInstalled" };
  if (!data.server) return { tone: "neutral", label: "settings.remote.wireguard.notSetUp" };
  if (data.running) return { tone: "success", label: "settings.remote.wireguard.on" };
  return { tone: "neutral", label: "settings.remote.wireguard.off" };
}

/** The server itself: install, set up, the on/off switch and the address people dial. */
export function ServerRow({ data, busy, onInstall, onEdit, onSwitch }: Props) {
  const view = data ? badge(data) : null;
  const server = data?.server ?? null;
  return (
    <ListRow leading={<AppIcon icon={ShieldCheck} tone="red" size={30} />}
      title={t("settings.remote.wireguard.title")}
      subtitle={server ? <span className={styles.mono}>{server.endpoint}:{server.port}</span> : t("settings.remote.wireguard.subtitle")}
      trailing={
        <span className={styles.trailing}>
          {view && <Badge tone={view.tone} dot>{t(view.label)}</Badge>}
          {data && !data.toolsInstalled && (
            <Button size="sm" variant="primary" disabled={busy} onClick={onInstall}>{t("settings.remote.wireguard.install")}</Button>
          )}
          {data?.toolsInstalled && (
            <Button size="sm" variant={server ? "secondary" : "primary"} disabled={busy} onClick={onEdit}>
              {t(server ? "settings.remote.wireguard.edit" : "settings.remote.wireguard.setUp")}
            </Button>
          )}
          {data?.toolsInstalled && server && (
            <Toggle label={t("settings.remote.wireguard.switch")} checked={server.enabled} disabled={busy} onChange={onSwitch} />
          )}
        </span>
      } />
  );
}
