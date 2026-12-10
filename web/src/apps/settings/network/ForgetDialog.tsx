import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";

type Props = {
  network: WifiNetworkDto;
  onCancel: () => void;
  onForget: (network: WifiNetworkDto) => void;
};

/**
 * Asks before forgetting a saved network. A network not in use is deleted at once, password
 * included, with no way back (the server keeps no restore point for it), so the warning says so;
 * the network in use goes through the usual confirm-or-undo countdown.
 */
export function ForgetDialog({ network, onCancel, onForget }: Props) {
  const description = network.inUse
    ? t("settings.network.forget.inUseHint", { ssid: network.ssid })
    : t("settings.network.forget.savedHint", { ssid: network.ssid });
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onCancel()}
      title={t("settings.network.forget.title", { ssid: network.ssid })}
      description={description}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="danger" onClick={() => onForget(network)}>{t("settings.network.wifi.forget")}</Button>
        </>
      }
    />
  );
}
