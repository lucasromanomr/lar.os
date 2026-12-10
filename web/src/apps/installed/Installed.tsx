import { Boxes, ChevronLeft, CircleAlert, Container, PanelLeft } from "lucide-react";
import { useState } from "react";
import { appsApi, type AppDto, type AppsOverviewDto } from "@/api/apps";
import { AppIcon, Button, EmptyState, IconButton, PageHeader, Sidebar, SidebarItem, SidebarSection, Spinner, SplitView, useMediaQuery } from "@/design";
import { t } from "@/i18n";
import { useAppHost } from "../host";
import { useAsync } from "@/lib/useAsync";
import { AppList } from "./AppList";
import { AppPane } from "./AppPane";
import { OtherContainers } from "./OtherContainers";
import { statusKey, statusTone } from "./status";
import styles from "./Installed.module.css";

/** Selection: an app id, the loose containers, or nothing (phone list). */
type Selection = { kind: "app"; id: string } | { kind: "other" } | null;

/**
 * Installed apps: a sidebar with each app and its state, and a pane with the selected app's
 * actions, usage, containers and logs. On a phone the list is the first screen.
 */
export function Installed() {
  const host = useAppHost();
  const phone = useMediaQuery("(max-width: 640px)");
  const stacked = host.layout === "screen" && phone;
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [selection, setSelection] = useState<Selection>(null);
  const overview = useAsync("apps", appsApi.overview);
  const data = overview.data;

  if (overview.failed && !data) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")} actions={<Button onClick={overview.reload}>{t("common.retry")}</Button>} />;
  }
  if (!data) return <Spinner label={t("common.loading")} className={styles.spinner} />;

  const selected = pick(data, selection, stacked);
  const sidebar = (
    <Sidebar label={t("apps.installed")}>
      <SidebarSection title={t("installed.apps")}>
        {data.apps.map((app) => (
          <SidebarItem
            key={app.id}
            label={app.name}
            icon={<AppIcon icon={Boxes} tone="indigo" size={28} src={app.icon ?? undefined} />}
            trailing={<span className={styles.dot} data-status={statusTone(app.status)} role="img" aria-label={t(statusKey(app.status))} />}
            selected={selected?.kind === "app" && selected.app.id === app.id}
            onSelect={() => setSelection({ kind: "app", id: app.id })}
          />
        ))}
      </SidebarSection>
      {data.otherContainers.length > 0 && (
        <SidebarSection title={t("installed.more")}>
          <SidebarItem
            label={t("installed.other")}
            icon={<AppIcon icon={Container} tone="graphite" size={28} />}
            trailing={data.otherContainers.length}
            selected={selected?.kind === "other"}
            onSelect={() => setSelection({ kind: "other" })}
          />
        </SidebarSection>
      )}
    </Sidebar>
  );

  const leading = stacked && selected ? (
    <IconButton label={t("common.back")} onClick={() => setSelection(null)}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : stacked ? undefined : (
    <IconButton label={t("installed.toggleSidebar")} pressed={sidebarOpen} onClick={() => setSidebarOpen((v) => !v)} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );
  const title = selected?.kind === "app" ? selected.app.name : selected?.kind === "other" ? t("installed.other") : t("apps.installed");

  return (
    <SplitView sidebar={sidebar} sidebarVisible={!stacked && sidebarOpen}>
      <PageHeader leading={leading} title={title} />
      {!data.dockerAvailable && <p className={styles.warning}>{t("installed.noDocker")}</p>}
      {selected?.kind === "app" ? (
        <AppPane key={selected.app.id} app={selected.app} onChanged={overview.reload} />
      ) : selected?.kind === "other" ? (
        <OtherContainers containers={data.otherContainers} />
      ) : data.apps.length === 0 ? (
        <EmptyState icon={Boxes} title={t("installed.empty")} description={t("installed.emptyHint")} />
      ) : (
        <AppList overview={data} onOpen={(id) => setSelection({ kind: "app", id })} onOther={() => setSelection({ kind: "other" })} />
      )}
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
