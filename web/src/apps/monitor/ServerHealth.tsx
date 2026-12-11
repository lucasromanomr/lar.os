import type { DiskMetrics } from "@/api/contracts";
import { backupsApi } from "@/api/backups";
import { cloudflareApi, tailscaleApi } from "@/api/remoteAccess";
import { requestOpenApp } from "@/apps/openRequests";
import { openSettingsPage } from "@/apps/settings/navigation";
import { useResource } from "@/apps/settings/useResource";
import { Badge, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useNow } from "@/shell/common/useNow";
import { backupAttention, CHECKING, exposureAttention, storageAttention, type Attention } from "./attention";
import styles from "./Monitor.module.css";

const REFRESH_MS = 60_000;

const BADGES = {
  ok: { tone: "success", label: "monitor.attention.checked" },
  warning: { tone: "warning", label: "monitor.level.warning" },
  critical: { tone: "danger", label: "monitor.level.critical" },
  unknown: { tone: "neutral", label: "monitor.attention.notVerified" },
  checking: { tone: "neutral", label: "monitor.attention.checking" },
} as const;

function HealthRow({ area, check }: { area: "storage" | "backups" | "remote"; check: Attention }) {
  const badge = BADGES[check.level];
  return <ListRow
    title={t(`settings.${area}`)}
    subtitle={<span className={styles.attentionMessage}>{t(check.message, check.vars)}</span>}
    trailing={<Badge tone={badge.tone} dot>{t(badge.label)}</Badge>}
    onClick={() => {
      openSettingsPage(area);
      requestOpenApp("settings");
    }}
  />;
}

/** An administrator's links to the storage, backup and public-access checks. */
export function ServerHealth({ disks, loadingStorage }: { disks: readonly DiskMetrics[] | undefined; loadingStorage: boolean }) {
  const backups = useResource(backupsApi.overview, REFRESH_MS);
  const tailscale = useResource(tailscaleApi.exposures, REFRESH_MS);
  const cloudflare = useResource(cloudflareApi.publications, REFRESH_MS);
  const now = useNow();
  const backup = !backups.data && !backups.failed ? CHECKING : backupAttention(backups.failed ? undefined : backups.data ?? undefined, now.getTime());
  const exposure = exposureAttention(tailscale.failed ? undefined : tailscale.data ?? undefined, cloudflare.failed ? undefined : cloudflare.data ?? undefined);
  const loadingExposure = (!tailscale.data && !tailscale.failed) || (!cloudflare.data && !cloudflare.failed);
  return (
    <ListGroup title={t("monitor.attention.title")} className={styles.attention}>
      <HealthRow area="storage" check={loadingStorage ? CHECKING : storageAttention(disks)} />
      <HealthRow area="backups" check={backup} />
      <HealthRow area="remote" check={exposure.level === "unknown" && loadingExposure ? CHECKING : exposure} />
    </ListGroup>
  );
}
