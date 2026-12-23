import { useRef, useState } from "react";
import type { AppUpdateDto } from "@/api/appJobs";
import { appsApi, type AppAction, type AppDto } from "@/api/apps";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { Badge, Button, ListGroup, ListRow, Section } from "@/design";
import { Activity } from "@/design/icons";
import { t, type MessageKey } from "@/i18n";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { isFinished } from "@/lib/appJobs/jobs";
import { jobPresence } from "@/lib/appJobs/presence";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { appPage } from "@/lib/appMenu";
import { LogViewer } from "./logs/LogViewer";
import { dismissJobLog, type AppSettingsTarget } from "./openAppSettings";
import { useScrollToSection } from "./useScrollToSection";
import { asPage, type SettingsPage } from "./settings/pages";
import { SettingsLinks } from "./settings/SettingsLinks";
import { StartupWait } from "./settings/dependencies/StartupWait";
import { SettingsSheet } from "./settings/SettingsSheet";
import { RunningVersions } from "./versions/RunningVersions";
import { Usage } from "./Usage";
import { AppAddressDetails } from "./AppAddressDetails";
import { AppHeader } from "./AppHeader";
import { portLabel } from "./status";
import { containerStatusDetails, containerTone } from "./containerStatus";
import styles from "./Installed.module.css";

type Props = {
  app: AppDto;
  update: AppUpdateDto | undefined;
  /** Without Docker nothing can be started, stopped or changed. */
  dockerAvailable: boolean;
  onChanged: () => void;
  /** A request to show one section of this app, from `openAppSettings`. */
  target?: AppSettingsTarget;
};

/** One installed app: header with actions, maintenance jobs, usage, settings, containers and logs. */
export function AppPane({ app, update, dockerAvailable, onChanged, target }: Props) {
  const pane = useRef<HTMLDivElement>(null);
  useScrollToSection(pane, target);
  const [busy, setBusy] = useState<AppAction | null>(null);
  const [failure, setFailure] = useState("");
  const [notice, setNotice] = useState<MessageKey | null>(null);
  // The settings page the person opened, and the `openAppSettings` request handled when they did.
  const [sheet, setSheet] = useState<{ page: SettingsPage | null; seq: number }>({ page: null, seq: 0 });
  const requested = target && target.seq > sheet.seq ? asPage(target.section) : null;
  const page = requested ?? sheet.page;
  const showPage = (next: SettingsPage | null) => setSheet({ page: next, seq: target?.seq ?? 0 });
  // The job log, open by the person or by an `openAppSettings(id, "joblog")` request.
  const [log, setLog] = useState(false);
  const logOpen = target?.section === "joblog" || log;
  const showLog = (open: boolean) => {
    setLog(open);
    if (!open && target) dismissJobLog(target.seq);
  };
  const job = useAppEvents().jobs.get(app.id);
  const running = job && !isFinished(job.phase) ? job : undefined;
  // A maintenance job (install, update, settings...) owns the app until it ends.
  const locked = busy !== null || running !== undefined || !dockerAvailable;
  const url = appPage(app);
  const refresh = `${job?.id ?? ""}:${job?.phase ?? ""}`;

  const act = (action: AppAction) => {
    setBusy(action);
    setFailure("");
    appsApi.act(app.id, action).then(
      () => (setBusy(null), onChanged()),
      (error) => (setBusy(null), setFailure(apiErrorText(error, {}, "installed.actionFailed"))),
    );
  };

  return (
    <div ref={pane} className={`${styles.pane} ${styles.forward}`}>
      <AppHeader
        app={app}
        job={running}
        presence={running ? jobPresence(running.kind, running.phase) : app.presence}
        url={url}
        locked={locked}
        onAct={act}
        onSettings={() => showPage("general")}
        update={update}
        onNotice={setNotice}
      />
      {running && <JobProgress job={running} />}
      {!running && app.presence === "unavailable" && <DelayedPage onRetry={onChanged} />}
      {job && (running || job.phase === "failed") && (
        <p className={styles.jobLog}>
          <Button size="sm" variant="plain" icon={<Activity aria-hidden="true" />} onClick={() => showLog(true)}>
            {t(job.kind === "install" ? "joblog.viewInstall" : "joblog.view")}
          </Button>
        </p>
      )}
      {job && <JobLogSheet jobId={job.id} appName={app.name} open={logOpen} onOpenChange={showLog} />}
      {job?.phase === "failed" && (
        <p className={styles.error}>
          {t("installed.jobFailedShort")}
          {job.errorCode
            ? ` ${apiErrorText(ruleError(job.errorCode, job.errorParams, job.error ?? ""), {}, "installed.actionFailed")}`
            : job.error && <code className="tech-detail">{job.error}</code>}
        </p>
      )}
      {(busy === "start" || busy === "restart") && <StartupWait appId={app.id} />}
      {failure && <p role="alert" className={styles.error}>{failure}</p>}
      {notice && <p className={styles.notice}>{t(notice)}</p>}

      <RunningVersions appId={app.id} refresh={refresh} onTags={() => showPage("imageTags")} />

      <Usage appId={app.id} />

      <AppAddressDetails app={app} />
      <SettingsLinks onOpen={showPage} />
      <SettingsSheet app={app} page={page} onPage={showPage} busy={running !== undefined || busy !== null} refresh={refresh} />

      <Section inset={false} title={t("installed.containers")}>
        <ListGroup>
          {app.containers.map((c) => (
            <ListRow
              key={c.id}
              title={c.service ?? c.name}
              subtitle={[c.image, portLabel(c), ...containerStatusDetails(c)].filter(Boolean).join(" · ")}
              trailing={<Badge tone={containerTone(c.state)} dot>{t(`installed.container.${c.state}`)}</Badge>}
            />
          ))}
        </ListGroup>
      </Section>

      <div data-section="logs">
        <Section inset={false} title={t("installed.logs")}>
          <LogViewer appId={app.id} />
        </Section>
      </div>
    </div>
  );
}

function DelayedPage({ onRetry }: { onRetry: () => void }) {
  return (
    <div className={styles.notice} role="status">
      {t("apps.store.readiness.delayed")}{" "}
      <Button variant="plain" size="sm" onClick={onRetry}>{t("apps.store.readiness.retry")}</Button>
    </div>
  );
}
