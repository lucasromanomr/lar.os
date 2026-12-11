import type { TailscaleSettingsDto } from "@/api/generated/TailscaleSettingsDto";
import { Button, ListRow } from "@/design";
import { t } from "@/i18n";
import styles from "./Remote.module.css";

type Props = {
  kept: TailscaleSettingsDto;
  /** Tailscale is on: its options change only by signing in again, so no Options button. */
  running: boolean;
  onOptions: () => void;
  onForget: () => void;
};

/** Whether LarOS keeps an auth key for signing in again, with Options and Forget key. */
export function TailscaleKeyRow({ kept, running, onOptions, onForget }: Props) {
  return (
    <ListRow title={t("settings.remote.tailscale.key")}
      subtitle={t(kept.hasKey ? "settings.remote.tailscale.keyKept" : "settings.remote.tailscale.keyNone")}
      trailing={<span className={styles.trailing}>
        {!running && <Button size="sm" variant="plain" onClick={onOptions}>{t("settings.remote.tailscale.options")}</Button>}
        {kept.hasKey && <Button size="sm" variant="plain" onClick={onForget}>{t("settings.remote.tailscale.forgetKey")}</Button>}
      </span>} />
  );
}
