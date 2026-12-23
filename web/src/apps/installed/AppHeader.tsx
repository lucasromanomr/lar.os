import { unavailablePublicApp } from "@/lib/PublicAppNotice";
import { Boxes, ExternalLink, Play, RotateCw, Settings, Square } from "@/design/icons";
import type { AppUpdateDto, JobDto, PresenceDto } from "@/api/appJobs";
import type { AppAction, AppDto } from "@/api/apps";
import { AppIcon, Badge, Button, IconButton, useMediaQuery } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { Maintenance } from "./manage/Maintenance";
import { openAppPage } from "@/lib/appMenu";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { presenceBadge } from "@/lib/appJobs/presence";
import { primaryAction } from "./status";
import styles from "./AppHeader.module.css";

type Props = {
  app: AppDto;
  /** What the app is doing: its running job, else its state. */
  presence: PresenceDto;
  job?: JobDto;
  /** The app's web page, or null when it has none. */
  url: string | null;
  /** Start, stop and restart wait while a job or another action runs. */
  locked: boolean;
  onAct: (action: AppAction) => void;
  onSettings: () => void;
  /** The newer version, for the update button and the "more" menu. */
  update: AppUpdateDto | undefined;
  onNotice: (notice: MessageKey | null) => void;
};

/** Top of an app's page: large icon, name, state and version, then the quick actions. */
export function AppHeader({ app, presence, job, url, locked, onAct, onSettings, update, onNotice }: Props) {
  const main = primaryAction(app.status);
  // Phones: smaller round buttons so every action fits one row.
  const compact = useMediaQuery("(max-width: 640px)");
  const size = compact ? "sm" : "md";
  const badge = presenceBadge(presence);
  return (
    <header className={`${styles.band} sq`} data-tone="indigo">
      <span className={styles.icon}>
        <JobIcon job={job}><AppIcon icon={Boxes} tone="indigo" size={64} src={app.icon} /></JobIcon>
      </span>
      <div className={styles.text}>
        <h2 className={styles.name}>{app.name}</h2>
        <p className={styles.meta}>
          <Badge tone={badge.tone} dot className={badge.busy ? styles.busy : undefined}>
            {t(badge.labelKey)}
          </Badge>
          {app.version && <span className={styles.version}>{t("installed.version", { version: app.version })}</span>}
        </p>
      </div>
      <div className={styles.actions}>
        {(url || unavailablePublicApp(app)) && (
          <Button variant="primary" size="sm" disabled={locked} icon={<ExternalLink aria-hidden="true" />} onClick={() => openAppPage(app)}>
            {t("installed.open")}
          </Button>
        )}
        {main && (
          <IconButton label={t(main === "start" ? "installed.start" : "installed.stop")} size={size} disabled={locked} onClick={() => onAct(main)}>
            {main === "start" ? <Play aria-hidden="true" /> : <Square aria-hidden="true" />}
          </IconButton>
        )}
        <IconButton label={t("installed.restart")} size={size} disabled={locked || app.status === "missing"} onClick={() => onAct("restart")}>
          <RotateCw aria-hidden="true" />
        </IconButton>
        <IconButton label={t("installed.menu.settingsShort")} size={size} onClick={onSettings}>
          <Settings aria-hidden="true" />
        </IconButton>
        <Maintenance app={app} update={update} busy={locked} onNotice={onNotice} compact={compact} />
      </div>
    </header>
  );
}
