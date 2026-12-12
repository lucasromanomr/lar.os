import { tailscaleApi } from "@/api/remoteAccess";
import { Badge, Tooltip, cx } from "@/design";
import { t } from "@/i18n";
import { usePolled } from "./widgets/server/usePolled";
import styles from "./Desktop.module.css";

/** Shows the server's Tailscale state and opens its settings on request. */
export function TailscaleIndicator({ onOpen }: { onOpen: () => void }) {
  const { data, failed } = usePolled("desktop:tailscale", tailscaleApi.status, 60_000);
  const state = failed ? undefined : data?.state;
  const status = failed ? t("shell.tailscaleUnavailable") : state ? t(`settings.remote.tailscale.${state}`) : t("common.loading");
  const label = t("shell.tailscaleStatus", { status });
  const tone = state === "running" ? "success" : state === "starting" || failed ? "warning" : "neutral";

  return (
    <Tooltip content={label}>
      <button type="button" className={cx(styles.pillButton, styles.tailscaleButton)} aria-label={label} onClick={onOpen}>
        <Badge tone={tone} dot>{t("settings.remote.tailscale")}</Badge>
      </button>
    </Tooltip>
  );
}
