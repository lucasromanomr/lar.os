import { ExternalLink, Play, RotateCw, Square } from "@/design/icons";
import { useState } from "react";
import type { AppUpdateDto } from "@/api/appJobs";
import { appsApi, type AppAction, type AppDto } from "@/api/apps";
import { Badge, Button, Card, ListGroup, ListRow, Section } from "@/design";
import { locale, t, type MessageKey } from "@/i18n";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { isFinished } from "@/lib/appJobs/jobs";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { formatBytes, formatPercent } from "@/lib/format";
import { appUrl } from "@/lib/appUrl";
import { useAsync } from "@/lib/useAsync";
import { LogViewer } from "./LogViewer";
import { Maintenance } from "./manage/Maintenance";
import { AppSettings } from "./settings/AppSettings";
import { RunningVersions } from "./versions/RunningVersions";
import { portLabel, primaryAction, statusKey, statusTone } from "./status";
import styles from "./Installed.module.css";

type Props = { app: AppDto; update: AppUpdateDto | undefined; onChanged: () => void };

/** One installed app: actions, maintenance jobs, usage, containers and logs. */
export function AppPane({ app, update, onChanged }: Props) {
  const [busy, setBusy] = useState<AppAction | null>(null);
  const [failed, setFailed] = useState(false);
  const [notice, setNotice] = useState<MessageKey | null>(null);
  const job = useAppEvents().jobs.get(app.id);
  const running = job && !isFinished(job.phase) ? job : undefined;
  const url = appUrl(app.webPort, app.webPath, location.hostname);
  const main = primaryAction(app.status);

  const act = (action: AppAction) => {
    setBusy(action);
    setFailed(false);
    appsApi.act(app.id, action).then(
      () => (setBusy(null), onChanged()),
      () => (setBusy(null), setFailed(true)),
    );
  };

  return (
    <div className={styles.pane}>
      <div className={styles.actions}>
        <Badge tone={statusTone(app.status)} dot>
          {t(statusKey(app.status))}
        </Badge>
        {app.version && <span className={styles.muted}>{t("installed.version", { version: app.version })}</span>}
        <span className={styles.spacer} />
        {url && (
          <Button variant="primary" size="sm" icon={<ExternalLink aria-hidden="true" />} onClick={() => window.open(url, "_blank", "noopener")}>
            {t("installed.open")}
          </Button>
        )}
        {main && (
          <Button size="sm" disabled={busy !== null} icon={main === "start" ? <Play aria-hidden="true" /> : <Square aria-hidden="true" />} onClick={() => act(main)}>
            {t(main === "start" ? "installed.start" : "installed.stop")}
          </Button>
        )}
        <Button size="sm" disabled={busy !== null || app.status === "missing"} icon={<RotateCw aria-hidden="true" />} onClick={() => act("restart")}>
          {t("installed.restart")}
        </Button>
        <Maintenance app={app} update={update} busy={running !== undefined} onNotice={setNotice} />
      </div>
      {running && <JobProgress job={running} />}
      {job?.phase === "failed" && <p className={styles.error}>{t("installed.jobFailed", { error: job.error ?? "" })}</p>}
      {failed && <p className={styles.error}>{t("installed.actionFailed")}</p>}
      {notice && <p className={styles.notice}>{t(notice)}</p>}

      <RunningVersions appId={app.id} refresh={`${job?.id ?? ""}:${job?.phase ?? ""}`} />

      <Usage appId={app.id} />

      <AppSettings appId={app.id} busy={running !== undefined} />

      <Section inset={false} title={t("installed.containers")}>
        <ListGroup>
          {app.containers.map((c) => (
            <ListRow key={c.id} title={c.service ?? c.name} subtitle={[c.image, portLabel(c)].filter(Boolean).join(" · ")} trailing={<span className={styles.muted}>{c.status}</span>} />
          ))}
        </ListGroup>
      </Section>

      <Section inset={false} title={t("installed.logs")}>
        <LogViewer appId={app.id} />
      </Section>
    </div>
  );
}

function Usage({ appId }: { appId: string }) {
  const usage = useAsync(`stats:${appId}`, () => appsApi.stats(appId));
  if (!usage.data) return null;
  return (
    <div className={styles.usage}>
      <Card variant="inset" padding="sm">
        <p className={styles.muted}>{t("installed.cpu")}</p>
        <p className={styles.stat}>{formatPercent(usage.data.cpuPercent, locale)}</p>
      </Card>
      <Card variant="inset" padding="sm">
        <p className={styles.muted}>{t("installed.memory")}</p>
        <p className={styles.stat}>{formatBytes(usage.data.memoryBytes, locale)}</p>
      </Card>
    </div>
  );
}
