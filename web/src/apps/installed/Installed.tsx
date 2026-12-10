import { Boxes, ChevronLeft, CircleAlert, PanelLeft, Plus } from "@/design/icons";
import { useState } from "react";
import { jobsApi } from "@/api/appJobs";
import { appsApi, type AppDto, type AppsOverviewDto } from "@/api/apps";
import { Button, EmptyState, IconButton, PageHeader, Spinner, SplitView, useMediaQuery } from "@/design";
import { t } from "@/i18n";
import { useReloadOnAppChanges } from "@/lib/appJobs/useReloadOnAppChanges";
import { useAppHost } from "../host";
import { useAsync } from "@/lib/useAsync";
import { AppList } from "./AppList";
import { AppPane } from "./AppPane";
import { InstalledSidebar } from "./InstalledSidebar";
import { CustomAppDialog } from "./manage/CustomAppDialog";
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
  const [sidebarOpen, setSidebarOpen] = useState(true);
  // The person's choice, and the `openAppSettings` request it was made after: a newer request wins.
  const [chosen, setChosen] = useState<{ selection: Selection; seq: number }>({ selection: null, seq: 0 });
  const [adding, setAdding] = useState(false);
  const target = useAppSettingsTarget();
  const seq = target?.seq ?? 0;
  const selection: Selection = target && chosen.seq < seq ? { kind: "app", id: target.appId } : chosen.selection;
  const setSelection = (next: Selection) => setChosen({ selection: next, seq });
  const overview = useAsync("apps", appsApi.overview);
  const updatesLoad = useAsync("apps:updates", jobsApi.updates);
  useReloadOnAppChanges(overview.reload);
  useReloadOnAppChanges(updatesLoad.reload);
  const data = overview.data;
  const updates = updatesLoad.data ?? [];

  if (overview.failed && !data) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={overview.reload}>{t("common.retry")}</Button>} />;
  }
  if (!data) return <Spinner label={t("common.loading")} className={styles.spinner} />;

  const selected = pick(data, selection, stacked);
  const leading = stacked && selected ? (
    <IconButton label={t("common.back")} onClick={() => setSelection(null)}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : stacked ? undefined : (
    <IconButton label={t("installed.toggleSidebar")} pressed={sidebarOpen} onClick={() => setSidebarOpen((v) => !v)} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );
  const add = (
    <IconButton label={t("installed.custom.add")} onClick={() => setAdding(true)}>
      <Plus aria-hidden="true" />
    </IconButton>
  );
  const title = selected?.kind === "app" ? selected.app.name : selected?.kind === "other" ? t("installed.other") : t("apps.installed");
  const sidebarSelection = selected?.kind === "app" ? { kind: "app" as const, id: selected.app.id } : selected;

  return (
    <SplitView sidebar={<InstalledSidebar data={data} updates={updates} selected={sidebarSelection} onSelect={setSelection} />} sidebarVisible={!stacked && sidebarOpen}>
      <PageHeader leading={leading} title={title} actions={stacked && selected ? undefined : add} />
      {!data.dockerAvailable && <p className={styles.warning}>{t("installed.noDocker")}</p>}
      {selected?.kind === "app" ? (
        <AppPane key={selected.app.id} app={selected.app} update={updates.find((u) => u.appId === selected.app.id)} onChanged={overview.reload} target={target?.appId === selected.app.id ? target : undefined} />
      ) : selected?.kind === "other" ? (
        <OtherContainers containers={data.otherContainers} />
      ) : data.apps.length === 0 ? (
        <EmptyState icon={Boxes} title={t("installed.empty")} description={t("installed.emptyHint")} />
      ) : (
        <AppList overview={data} updates={updates} onOpen={(id) => setSelection({ kind: "app", id })} onOther={() => setSelection({ kind: "other" })} />
      )}
      <CustomAppDialog open={adding} onOpenChange={setAdding} onStarted={(id) => setSelection({ kind: "app", id })} />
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
