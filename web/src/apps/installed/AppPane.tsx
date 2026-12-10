import { ExternalLink, Play, RotateCw, Settings, Square } from "@/design/icons";
import { useRef, useState } from "react";
import type { AppUpdateDto } from "@/api/appJobs";
import { appsApi, type AppAction, type AppDto } from "@/api/apps";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { Badge, Button, ListGroup, ListRow, Section } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { JobProgress } from "@/lib/appJobs/JobProgress";
import { isFinished } from "@/lib/appJobs/jobs";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { appUrl } from "@/lib/appUrl";
import { LogViewer } from "./LogViewer";
import type { AppSettingsTarget } from "./openAppSettings";
import { useScrollToSection } from "./useScrollToSection";
import { Maintenance } from "./manage/Maintenance";
import { asPage, type SettingsPage } from "./settings/pages";
import { SettingsLinks } from "./settings/SettingsLinks";
import { SettingsSheet } from "./settings/SettingsSheet";
import { RunningVersions } from "./versions/RunningVersions";
import { Usage } from "./Usage";
import { portLabel, primaryAction, statusKey, statusTone } from "./status";
import { containerStatusText } from "./containerStatus";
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

/** One installed app: actions, maintenance jobs, usage, settings, containers and logs. */
export function AppPane({ app, update, dockerAvailable, onChanged, target }: Props) {
  const pane = useRef<HTMLDivElement>(null);
  useScrollToSection(pane, target);
  const [busy, setBusy] = useState<AppAction | null>(null);
  const [failed, setFailed] = useState(false);
  const [notice, setNotice] = useState<MessageKey | null>(null);
  // The settings page the person opened, and the `openAppSettings` request handled when they did.
  const [sheet, setSheet] = useState<{ page: SettingsPage | null; seq: number }>({ page: null, seq: 0 });
  const requested = target && target.seq > sheet.seq ? asPage(target.section) : null;
  const page = requested ?? sheet.page;
  const showPage = (next: SettingsPage | null) => setSheet({ page: next, seq: target?.seq ?? 0 });
  const job = useAppEvents().jobs.get(app.id);
  const running = job && !isFinished(job.phase) ? job : undefined;
  // A maintenance job (install, update, settings...) owns the app until it ends.
  const locked = busy !== null || running !== undefined || !dockerAvailable;
  const url = appUrl(app.webPort, app.webPath, location.hostname);
  const main = primaryAction(app.status);
  const refresh = `${job?.id ?? ""}:${job?.phase ?? ""}`;

  const act = (action: AppAction) => {
    setBusy(action);
    setFailed(false);
    appsApi.act(app.id, action).then(
      () => (setBusy(null), onChanged()),
      () => (setBusy(null), setFailed(true)),
    );
  };

  return (
    <div ref={pane} className={`${styles.pane} ${styles.forward}`}>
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
          <Button size="sm" disabled={locked} icon={main === "start" ? <Play aria-hidden="true" /> : <Square aria-hidden="true" />} onClick={() => act(main)}>
            {t(main === "start" ? "installed.start" : "installed.stop")}
          </Button>
        )}
        <Button size="sm" disabled={locked || app.status === "missing"} icon={<RotateCw aria-hidden="true" />} onClick={() => act("restart")}>
          {t("installed.restart")}
        </Button>
        <Button size="sm" icon={<Settings aria-hidden="true" />} onClick={() => showPage("general")}>
          {t("installed.menu.settingsShort")}
        </Button>
        <Maintenance app={app} update={update} busy={running !== undefined || !dockerAvailable} onNotice={setNotice} />
      </div>
      {running && <JobProgress job={running} />}
      {job?.phase === "failed" && (
        <p className={styles.error}>
          {t("installed.jobFailedShort")}
          {job.errorCode
            ? ` ${apiErrorText(ruleError(job.errorCode, job.errorParams, job.error ?? ""), {}, "installed.actionFailed")}`
            : job.error && <code className="tech-detail">{job.error}</code>}
        </p>
      )}
      {failed && <p className={styles.error}>{t("installed.actionFailed")}</p>}
      {notice && <p className={styles.notice}>{t(notice)}</p>}

      <RunningVersions appId={app.id} refresh={refresh} />

      <Usage appId={app.id} />

      <SettingsLinks onOpen={showPage} />
      <SettingsSheet appId={app.id} appName={app.name} page={page} onPage={showPage} busy={running !== undefined} refresh={refresh} />

      <Section inset={false} title={t("installed.containers")}>
        <ListGroup>
          {app.containers.map((c) => (
            <ListRow key={c.id} title={c.service ?? c.name} subtitle={[c.image, portLabel(c)].filter(Boolean).join(" · ")} trailing={<span className={styles.muted}>{containerStatusText(c)}</span>} />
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
