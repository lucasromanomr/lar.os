import { useEffect, useRef, useState } from "react";
import { Container, Trash2 } from "@/design/icons";
import { Button, Dialog, EmptyState, Spinner } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import shared from "../Settings.module.css";
import { AutoCleanGroup } from "./AutoCleanGroup";
import { CategoryGroup } from "./CategoryGroup";
import { CleanupResult } from "./CleanupResult";
import { isEmptyScope } from "./dockerLogic";
import styles from "./Docker.module.css";
import { PreviewGroups } from "./PreviewGroups";
import { UsageOverview } from "./UsageOverview";
import { useDockerCleanup } from "./useDockerCleanup";

/** Docker: how much space it holds, a reviewed cleanup by category, and the weekly cleanup. */
export function DockerPage() {
  const docker = useDockerCleanup();
  const { usage, action, plan } = docker;
  const [confirming, setConfirming] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  // A new preview or result appears below the overview: bring it into view.
  useEffect(() => {
    if (plan || docker.report) anchor.current?.scrollIntoView({ block: "start", behavior: "smooth" });
  }, [plan, docker.report]);
  const size = (bytes: number) => formatBytes(bytes, locale);

  if (!usage.data) {
    return (
      <div className={shared.page}>
        {usage.failed
          ? <EmptyState icon={Container} title={t("settings.docker.unavailable")} actions={<Button onClick={() => void usage.reload()}>{t("common.retry")}</Button>} />
          : <div className={styles.loading}><Spinner label={t("common.loading")} /></div>}
      </div>
    );
  }
  const count = plan?.remove.length ?? 0;
  const confirm = () => {
    setConfirming(false);
    void docker.clean();
  };
  return (
    <div className={shared.page}>
      {action.error && <p className={styles.banner} role="alert">{action.error}</p>}
      <UsageOverview space={usage.data} />
      <div ref={anchor} className={styles.anchor} />
      {docker.report && <CleanupResult report={docker.report} />}
      {plan ? (
        <>
          <PreviewGroups plan={plan} />
          <div className={styles.actions}>
            <Button variant="plain" onClick={docker.back} disabled={action.busy !== null}>{t("common.back")}</Button>
            <Button variant="danger" icon={<Trash2 size={16} />} disabled={count === 0 || action.busy !== null} onClick={() => setConfirming(true)}>
              {action.busy === "clean" ? t("settings.docker.cleaning") : t("settings.docker.clean", { size: size(plan.reclaimableBytes) })}
            </Button>
          </div>
        </>
      ) : (
        <>
          <CategoryGroup space={usage.data} scope={docker.scope} onChange={docker.setScope} />
          <div className={styles.actions}>
            <Button variant="primary" disabled={isEmptyScope(docker.scope) || action.busy !== null} onClick={() => void docker.review()}>
              {action.busy === "preview" ? t("settings.docker.reviewing") : t("settings.docker.review")}
            </Button>
          </div>
        </>
      )}
      <AutoCleanGroup auto={docker.auto.data} busy={action.busy === "auto"} onChange={(on) => void docker.setAuto(on)} />
      <Dialog open={confirming} onOpenChange={setConfirming}
        title={t(count === 1 ? "settings.docker.confirm.titleOne" : "settings.docker.confirm.titleMany", { count })}
        description={t("settings.docker.confirm.body", { size: size(plan?.reclaimableBytes ?? 0) })}
        actions={<>
          <Button variant="plain" onClick={() => setConfirming(false)}>{t("settings.cancel")}</Button>
          <Button variant="danger" onClick={confirm}>{t("settings.docker.confirm.action")}</Button>
        </>} />
    </div>
  );
}
