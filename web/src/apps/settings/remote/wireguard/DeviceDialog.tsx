import { useEffect, useState } from "react";
import type { WireguardClientConfigDto } from "@/api/generated/WireguardClientConfigDto";
import type { WireguardClientDto } from "@/api/generated/WireguardClientDto";
import { wireguardApi } from "@/api/wireguard";
import { Button, Dialog, QrCode, Spinner } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";
import { saveFile } from "./device";

type Props = {
  device: WireguardClientDto;
  onClose: () => void;
  /** Removes the device; answers the translated failure, or `null`. */
  onRemove: () => Promise<string | null>;
};

/** A device's QR code to scan with the WireGuard app, its `.conf` file, and removing it. */
export function DeviceDialog({ device, onClose, onRemove }: Props) {
  const [config, setConfig] = useState<WireguardClientConfigDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    let live = true;
    wireguardApi.config(device.id).then(
      (c) => live && setConfig(c),
      () => live && setError(t("settings.remote.wireguard.configFailed")),
    );
    return () => {
      live = false;
    };
  }, [device.id]);

  const remove = async () => {
    if (!confirming) return setConfirming(true);
    setError(await onRemove());
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={device.name}
      description={t("settings.remote.wireguard.scanHint")}
      actions={
        <>
          <Button variant="plain" onClick={() => void remove()}>
            {t(confirming ? "settings.remote.wireguard.removeConfirm" : "settings.remote.wireguard.remove")}
          </Button>
          <Button disabled={!config} onClick={() => config && saveFile(config.fileName, config.text)}>
            {t("settings.remote.wireguard.download")}
          </Button>
          <Button variant="primary" onClick={onClose}>{t("common.close")}</Button>
        </>
      }>
      <div className={styles.qrBox}>
        {config
          ? <QrCode value={config.text} label={t("settings.remote.wireguard.qr", { name: device.name })} />
          : !error && <Spinner label={t("common.loading")} />}
      </div>
      <p className={styles.note}>{t("settings.remote.wireguard.secretHint")}</p>
      {error && <p className={styles.error} role="alert">{error}</p>}
    </Dialog>
  );
}
