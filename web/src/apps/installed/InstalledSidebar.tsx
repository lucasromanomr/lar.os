import { ArrowUp, Boxes, Container } from "@/design/icons";
import type { AppUpdateDto } from "@/api/appJobs";
import type { ReactNode } from "react";
import type { AppDto } from "@/api/apps";
import type { AppResults } from "./filterInstalled";
import { AppIcon, Badge, Sidebar, SidebarItem, SidebarSection } from "@/design";
import { t } from "@/i18n";
import { AppMenuArea, type AppMenuContext } from "./menu/AppMenuArea";
import { InstallRow } from "./InstallRow";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { activeJob, phaseKey, type JobsByApp } from "@/lib/appJobs/jobs";
import { presenceBadge } from "@/lib/appJobs/presence";
import styles from "./Installed.module.css";

type Props = {
  results: AppResults;
  controls: ReactNode;
  menu: AppMenuContext;
  selected: { kind: "app"; id: string } | { kind: "other" } | null;
  onSelect: (selection: { kind: "app"; id: string } | { kind: "other" }) => void;
};

/** Every app with its state (or an "Update" badge) and its context menu, then the loose containers. */
export function InstalledSidebar({ results, controls, menu, selected, onSelect }: Props) {
  const { apps, pending, otherCount } = results;
  return (
    <Sidebar label={t("apps.installed")} header={controls}>
      {(apps.length > 0 || pending.length > 0) && <SidebarSection title={t("installed.apps")}>
        {pending.map((job) => <InstallRow key={job.id} job={job} sidebar />)}
        {apps.map((app, i) => (
          <AppMenuArea key={app.id} app={app} menu={menu} index={i}>
            <SidebarItem
              label={app.name}
              icon={<JobIcon job={menu.jobs.get(app.id)}><AppIcon icon={Boxes} tone="indigo" size={28} src={app.icon} /></JobIcon>}
              trailing={<AppTrailing app={app} updates={menu.updates} jobs={menu.jobs} />}
              selected={selected?.kind === "app" && selected.id === app.id}
              onSelect={() => onSelect({ kind: "app", id: app.id })}
            />
          </AppMenuArea>
        ))}
      </SidebarSection>}
      {otherCount > 0 && (
        <SidebarSection title={t("installed.more")}>
          <SidebarItem
            label={t("installed.other")}
            icon={<AppIcon icon={Container} tone="graphite" size={28} />}
            trailing={otherCount}
            selected={selected?.kind === "other"}
            onSelect={() => onSelect({ kind: "other" })}
          />
        </SidebarSection>
      )}
    </Sidebar>
  );
}

/**
 * What a job is doing (install, update...), an "Update" badge when the store has a newer version,
 * else the state. The sidebar is narrow, so there it shrinks to a dot or a small arrow.
 */
export function AppTrailing({ app, updates, jobs, full }: { app: AppDto; updates: readonly AppUpdateDto[]; jobs: JobsByApp; full?: boolean }) {
  const job = activeJob(jobs, app.id);
  const update = updates.some((u) => u.appId === app.id);
  if (!full) {
    if (job) return <span className={styles.dot} data-status="accent" role="img" aria-label={t(phaseKey(job.phase))} />;
    if (update) {
      return (
        <span className={styles.pip} role="img" aria-label={t("installed.updateBadge")} title={t("installed.updateBadge")}>
          <ArrowUp aria-hidden="true" />
        </span>
      );
    }
    return <span className={styles.dot} data-status={presenceBadge(app.presence).tone} role="img" aria-label={t(presenceBadge(app.presence).labelKey)} />;
  }
  if (job) {
    return (
      <Badge tone="accent">
        <span className={styles.busy} aria-hidden="true" />
        {t(phaseKey(job.phase))}
      </Badge>
    );
  }
  if (update) return <Badge tone="accent">{t("installed.updateBadge")}</Badge>;
  const badge = presenceBadge(app.presence);
  return <Badge tone={badge.tone} dot>{t(badge.labelKey)}</Badge>;
}
