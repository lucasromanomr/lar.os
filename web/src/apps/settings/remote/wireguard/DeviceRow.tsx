import { Laptop, Smartphone } from "@/design/icons";
import type { WireguardClientDto } from "@/api/generated/WireguardClientDto";
import { AppIcon, Button, ListRow, Toggle } from "@/design";
import { locale, t } from "@/i18n";
import styles from "../Remote.module.css";
import { deviceState, isOnline } from "./device";

type Props = {
  device: WireguardClientDto;
  now: number;
  busy: boolean;
  onShow: () => void;
  onSwitch: (enabled: boolean) => void;
};

/** One device: name, VPN address, whether it is connected and its traffic, with QR and on/off. */
export function DeviceRow({ device, now, busy, onShow, onSwitch }: Props) {
  const state = deviceState(device, now, locale);
  const phone = /phone|celular|android|pixel|galaxy/i.test(device.name);
  return (
    <ListRow
      leading={<AppIcon icon={phone ? Smartphone : Laptop} tone={isOnline(device, now) ? "green" : "graphite"} size={30} />}
      title={device.name}
      subtitle={<><span className={styles.mono}>{device.address}</span> · {t(state.key, state.vars)}</>}
      trailing={
        <span className={styles.trailing}>
          <Button size="sm" onClick={onShow}>{t("settings.remote.wireguard.show")}</Button>
          <Toggle label={t("settings.remote.wireguard.deviceSwitch", { name: device.name })} checked={device.enabled}
            disabled={busy} onChange={onSwitch} />
        </span>
      } />
  );
}
