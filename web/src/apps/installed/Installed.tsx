import { ChevronLeft, CircleAlert, PanelLeft, Plus } from "@/design/icons";
import { useState } from "react";
import { jobsApi } from "@/api/appJobs";
import { appsApi, type AppDto, type AppsOverviewDto } from "@/api/apps";
import { Button, EmptyState, IconButton, PageHeader, Spinner, SplitView, useMediaQuery, useSidebarOpen, useTitleSlot } from "@/design";
import { t } from "@/i18n";
import { JobLogSheet } from "@/lib/appJobs/JobLogSheet";
import { useAppEvents } from "@/lib/appJobs/useAppEvents";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAppHost } from "../host";
import { useAsync } from "@/lib/useAsync";
import { AppList } from "./AppList";
import { AppPane } from "./AppPane";
import { InstalledSidebar } from "./InstalledSidebar";
import { CustomAppDialog } from "./manage/CustomAppDialog";
import type { AppMenuContext } from "./menu/AppMenuArea";
import { useAppSettingsTarget } from "./openAppSettings";
import { OtherContainers } from "./OtherContainers";
import styles from "./Installed.module.css";

/** Selection: an app id, the loose containers, or nothing (phone list). */
type Selection = { kind: "app"; id: string } | { kind: "other" } | null;

/**
 * Installed apps: a sidebar with each app and its state, and a pane with the selected app's
 * actions, jobs, usage, containers and logs. On a phone the list is the first screen.
 */
export function Installed() {
  const host = useAppHost();
  const phone = useMediaQuery("(max-width: 640px)");
  const stacked = host.layout === "screen" && phone;
  const [sidebarOpen, setSidebarOpen, toggleSidebar] = useSidebarOpen("installed");
  // In a window the toggle lives in the title bar; full screen, the header brings the sidebar back.
  const titleSlot = useTitleSlot();
  // The person's choice, and the `openAppSettings` request it was made after: a newer request wins.
  const [chosen, setChosen] = useState<{ selection: Selection; seq: number }>({ selection: null, seq: 0 });
  const [adding, setAdding] = useState(false);
  const [failed, setFailed] = useState(false);
  // The last `openAppSettings` request for the log of an app that is not installed yet, once closed.
  const [ghostLogClosed, setGhostLogClosed] = useState(0);
  const target = useAppSettingsTarget();
  const seq = target?.seq ?? 0;
  const fresh = target && chosen.seq < seq ? target : undefined;
  const selection: Selection = fresh ? { kind: "app", id: fresh.appId } : chosen.selection;
  const setSelection = (next: Selection) => setChosen({ selection: next, seq });
  const overview = useAsync("apps", appsApi.overview);
  const updatesLoad = useAsync("apps:updates", jobsApi.updates);
  useReloadOnAppChanges(overview.reload);
  useReloadOnAppChanges(updatesLoad.reload);
  const { jobs } = useAppEvents();
  const data = overview.data;
  const updates = updatesLoad.data ?? [];

  if (overview.failed && !data) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={overview.reload}>{t("common.retry")}</Button>} />;
  }
  if (!data) return <Spinner label={t("common.loading")} className={styles.spinner} />;

  const menu: AppMenuContext = { updates, jobs, dockerAvailable: data.dockerAvailable, onChanged: overview.reload, onFailed: () => setFailed(true) };
  const selected = pick(data, selection, stacked);
  const leading = stacked && selected ? (
    <IconButton label={t("common.back")} onClick={() => setSelection(null)}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : stacked || sidebarOpen || titleSlot ? undefined : (
    <IconButton label={t("common.showSidebar")} pressed={false} onClick={toggleSidebar} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );
  const add = (
    <IconButton label={t("installed.custom.add")} disabled={!data.dockerAvailable} onClick={() => setAdding(true)}>
      <Plus aria-hidden="true" />
    </IconButton>
  );
  // An app's page shows its name in its own header band.
  const title = selected?.kind === "app" ? "" : selected?.kind === "other" ? t("installed.other") : t("apps.installed");
  const sidebarSelection = selected?.kind === "app" ? { kind: "app" as const, id: selected.app.id } : selected;
  const pickApp = (id: string) => (setFailed(false), setSelection({ kind: "app", id }));
  // An app still being installed has no page yet: its log opens on its own.
  const ghostJob = target?.section === "joblog" && target.seq > ghostLogClosed && !data.apps.some((a) => a.id === target.appId) ? jobs.get(target.appId) : undefined;

  return (
    <SplitView sidebar={<InstalledSidebar data={data} menu={menu} selected={sidebarSelection} onSelect={(s) => (setFailed(false), setSelection(s))} />} sidebarVisible={!stacked && sidebarOpen}
      onDismiss={() => setSidebarOpen(false)} dismissLabel={t("installed.toggleSidebar")} sidebarToggle={stacked ? undefined : { label: t("common.hideSidebar"), showLabel: t("common.showSidebar"), onToggle: toggleSidebar }}>
      <PageHeader leading={leading} title={title} actions={stacked && selected ? undefined : add} />
      {!data.dockerAvailable && <p className={styles.warning}>{t("installed.noDocker")}</p>}
      {failed && <p className={styles.warning} role="alert">{t("installed.actionFailed")}</p>}
      {selected?.kind === "app" ? (
        <AppPane
          key={selected.app.id}
          app={selected.app}
          update={updates.find((u) => u.appId === selected.app.id)}
          dockerAvailable={data.dockerAvailable}
          onChanged={overview.reload}
          target={fresh?.appId === selected.app.id ? fresh : undefined}
        />
      ) : selected?.kind === "other" ? (
        <OtherContainers containers={data.otherContainers} />
      ) : (
        <AppList overview={data} menu={menu} onOpen={pickApp} onOther={() => setSelection({ kind: "other" })} />
      )}
      <CustomAppDialog open={adding} onOpenChange={setAdding} onStarted={pickApp} />
      {ghostJob && <JobLogSheet jobId={ghostJob.id} appName={ghostJob.appName} open onOpenChange={() => setGhostLogClosed(seq)} />}
    </SplitView>
  );
}

type Picked = { kind: "app"; app: AppDto } | { kind: "other" } | null;

/** The selected item, falling back to the first app on wide layouts. */
function pick(data: AppsOverviewDto, selection: Selection, stacked: boolean): Picked {
  if (selection?.kind === "other") return selection;
  const app = data.apps.find((a) => selection?.kind === "app" && a.id === selection.id) ?? (stacked ? undefined : data.apps[0]);
  return app ? { kind: "app", app } : null;
}
