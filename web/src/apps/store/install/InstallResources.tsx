import { jobsApi } from "@/api/appJobs";
import { Card } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { useAsync } from "@/lib/useAsync";
import styles from "./Resources.module.css";

function size(bytes: number | null | undefined) {
  return typeof bytes !== "number" ? t("apps.store.readiness.unknown") : formatBytes(bytes, locale);
}

/** The registry can be slow. Estimates arrive separately and never gate installation. */
export function InstallResources({ id }: { id: string }) {
  const { data, loading } = useAsync(id, () => jobsApi.installCost(id));
  const cached = data?.cachedBytes;
  const free = data?.freeBytes;
  const download = data?.downloadBytes;
  const checkSpace = typeof free === "number" && typeof download === "number" && free < download;
  const pending = t("apps.store.readiness.checking");
  return (
    <Card variant="inset" padding="sm" className={styles.cost} aria-live="polite" aria-busy={loading}>
      <dl className={styles.facts}>
        <div>
          <dt>{t("apps.store.readiness.download")}</dt>
          <dd>{loading ? pending : size(download)}</dd>
        </div>
        <div>
          <dt>{t("apps.store.readiness.free")}</dt>
          <dd>{loading ? pending : size(free)}</dd>
        </div>
        {data?.arch && (
          <div>
            <dt>{t("apps.store.readiness.arch")}</dt>
            <dd>{data.arch === "amd64" ? "x86_64" : data.arch.toUpperCase()}</dd>
          </div>
        )}
      </dl>
      {typeof cached === "number" && cached > 0 && <p>{t("apps.store.readiness.cached", { size: size(cached) })}</p>}
      {checkSpace && <strong>{t("apps.store.readiness.low")}</strong>}
      <p>{t("apps.store.readiness.storage")}</p>
    </Card>
  );
}
