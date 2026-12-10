import { Boxes, Container } from "@/design/icons";
import type { AppUpdateDto } from "@/api/appJobs";
import type { AppDto, AppsOverviewDto } from "@/api/apps";
import { AppIcon, Badge, Sidebar, SidebarItem, SidebarSection } from "@/design";
import { t } from "@/i18n";
import { AppMenuArea, type AppMenuContext } from "./menu/AppMenuArea";
import { statusKey, statusTone } from "./status";
import styles from "./Installed.module.css";

type Props = {
  data: AppsOverviewDto;
  menu: AppMenuContext;
  selected: { kind: "app"; id: string } | { kind: "other" } | null;
  onSelect: (selection: { kind: "app"; id: string } | { kind: "other" }) => void;
};

/** Every app with its state (or an "Update" badge) and its context menu, then the loose containers. */
export function InstalledSidebar({ data, menu, selected, onSelect }: Props) {
  return (
    <Sidebar label={t("apps.installed")}>
      <SidebarSection title={t("installed.apps")}>
        {data.apps.map((app, i) => (
          <AppMenuArea key={app.id} app={app} menu={menu} index={i}>
            <SidebarItem
              label={app.name}
              icon={<AppIcon icon={Boxes} tone="indigo" size={28} src={app.icon ?? undefined} />}
              trailing={<AppTrailing app={app} updates={menu.updates} />}
              selected={selected?.kind === "app" && selected.id === app.id}
              onSelect={() => onSelect({ kind: "app", id: app.id })}
            />
          </AppMenuArea>
        ))}
      </SidebarSection>
      {data.otherContainers.length > 0 && (
        <SidebarSection title={t("installed.more")}>
          <SidebarItem
            label={t("installed.other")}
            icon={<AppIcon icon={Container} tone="graphite" size={28} />}
            trailing={data.otherContainers.length}
            selected={selected?.kind === "other"}
            onSelect={() => onSelect({ kind: "other" })}
          />
        </SidebarSection>
      )}
    </Sidebar>
  );
}

/** An "Update" badge when the store has a newer version, else the state dot. */
export function AppTrailing({ app, updates, full }: { app: AppDto; updates: readonly AppUpdateDto[]; full?: boolean }) {
  if (updates.some((u) => u.appId === app.id)) return <Badge tone="accent">{t("installed.updateBadge")}</Badge>;
  if (full) return <Badge tone={statusTone(app.status)} dot>{t(statusKey(app.status))}</Badge>;
  return <span className={styles.dot} data-status={statusTone(app.status)} role="img" aria-label={t(statusKey(app.status))} />;
}
