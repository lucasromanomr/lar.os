import { Plus, RefreshCw, Wifi, WifiOff } from "@/design/icons";
import type { NetworkStatusDto } from "@/api/generated/NetworkStatusDto";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { AppIcon, Button, ListGroup, ListRow, Spinner, Toggle } from "@/design";
import { t } from "@/i18n";
import styles from "./Network.module.css";
import { WifiRow } from "./WifiRow";
import { sortNetworks, wifiIsOnlyRoute } from "./wifi";

type Props = {
  status: NetworkStatusDto;
  networks: readonly WifiNetworkDto[];
  busy: boolean;
  scanning: boolean;
  onScan: () => void;
  onToggle: (enabled: boolean) => void;
  onJoin: (network: WifiNetworkDto | null) => void;
  onDisconnect: () => void;
  /** Asks first: see `ForgetDialog`. */
  onForget: (network: WifiNetworkDto) => void;
};

/** Wi-Fi radio switch, the visible networks and the way into a hidden one. */
export function WifiGroup({ status, networks, busy, scanning, onScan, onToggle, onJoin, onDisconnect, onForget }: Props) {
  const hasAdapter = status.interfaces.some((i) => i.kind === "wifi");
  if (!hasAdapter) return null;
  const locked = wifiIsOnlyRoute(status.interfaces);
  const title = (
    <span className={styles.groupTitle}>
      {t("settings.network.wifi")}
      {status.wifiEnabled && (
        <Button size="sm" variant="plain" disabled={scanning || busy} onClick={onScan}
          icon={scanning ? <Spinner size={14} label={t("settings.network.wifi.scanning")} /> : <RefreshCw aria-hidden="true" />}>
          {t("settings.network.wifi.scan")}
        </Button>
      )}
    </span>
  );
  return (
    <ListGroup anchor="settings.network.wifi" title={title} footer={locked ? t("settings.network.wifi.onlyRoute") : undefined}>
      <ListRow
        leading={<AppIcon icon={status.wifiEnabled ? Wifi : WifiOff} tone="blue" size={30} />}
        title={t("settings.network.wifi")}
        trailing={<Toggle label={t("settings.network.wifi")} checked={status.wifiEnabled} disabled={busy || (status.wifiEnabled && locked)} onChange={onToggle} />}
      />
      {status.wifiEnabled && sortNetworks(networks).map((network) => (
        <WifiRow key={network.ssid} network={network} disabled={busy} locked={locked}
          onJoin={onJoin} onDisconnect={onDisconnect} onForget={onForget} />
      ))}
      {status.wifiEnabled && (
        <ListRow leading={<AppIcon icon={Plus} tone="graphite" size={30} />} title={t("settings.network.wifi.other")}
          onClick={busy ? undefined : () => onJoin(null)} />
      )}
    </ListGroup>
  );
}
