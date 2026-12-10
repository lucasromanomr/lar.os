import { Check, Ellipsis, Lock, Wifi, WifiHigh, WifiLow, WifiZero } from "@/design/icons";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { AppIcon, IconButton, ListRow, Menu, type MenuItem } from "@/design";
import { t } from "@/i18n";
import styles from "./Network.module.css";
import { canJoin, signalBars } from "./wifi";

const BARS = [WifiZero, WifiLow, WifiHigh, Wifi] as const;

type Props = {
  network: WifiNetworkDto;
  disabled: boolean;
  /** Wi-Fi is the only way out: disconnecting or forgetting the network in use is refused. */
  locked: boolean;
  onJoin: (network: WifiNetworkDto) => void;
  onDisconnect: () => void;
  /** Asks first: see `ForgetDialog`. */
  onForget: (network: WifiNetworkDto) => void;
};

function subtitle(network: WifiNetworkDto): string {
  const state = network.inUse ? t("settings.network.wifi.connected") : network.known ? t("settings.network.wifi.saved") : null;
  return [state, t(`settings.network.security.${network.security}`), network.band === "other" ? null : network.band]
    .filter(Boolean)
    .join(" · ");
}

/** One visible network: signal bars, lock when secured, a check when in use, and its actions. */
export function WifiRow({ network, disabled, locked, onJoin, onDisconnect, onForget }: Props) {
  const joinable = canJoin(network) && !network.inUse;
  const items: MenuItem[] = [];
  if (joinable) items.push({ label: t("settings.network.wifi.join"), onSelect: () => onJoin(network), disabled });
  if (network.inUse) items.push({ label: t("settings.network.wifi.disconnect"), onSelect: onDisconnect, disabled: disabled || locked });
  if (network.known) {
    items.push({ label: t("settings.network.wifi.forget"), danger: true, onSelect: () => onForget(network), disabled: disabled || (locked && network.inUse) });
  }
  const Bars = BARS[signalBars(network.signalPercent)];
  return (
    <ListRow
      leading={<AppIcon icon={Bars} tone={network.inUse ? "blue" : "graphite"} size={30} />}
      title={network.ssid}
      subtitle={subtitle(network)}
      selected={network.inUse}
      onClick={joinable && !disabled ? () => onJoin(network) : undefined}
      trailing={
        <span className={styles.trailing}>
          {network.inUse && <Check className={styles.inUse} aria-label={t("settings.network.wifi.connected")} />}
          {network.security !== "open" && <Lock aria-label={t("settings.network.wifi.secured")} />}
          {items.length > 0 && (
            <Menu
              align="end"
              items={items}
              trigger={
                <IconButton label={t("settings.network.wifi.actions", { ssid: network.ssid })} size="sm" variant="ghost">
                  <Ellipsis aria-hidden="true" />
                </IconButton>
              }
            />
          )}
        </span>
      }
    />
  );
}
