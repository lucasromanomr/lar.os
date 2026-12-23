import { ChevronLeft, PanelLeft } from "@/design/icons";
import { useState } from "react";
import { AppIcon, IconButton, PageHeader, Sidebar, SidebarItem, SidebarSection, SplitView, useMediaQuery, useSidebarOpen, useTitleSlot } from "@/design";
import { t } from "@/i18n";
import { useAppHost } from "../host";
import { useSettingsRequest } from "./navigation";
import { ProfileCard } from "./account/ProfileCard";
import { searchSettings, type Destination } from "./settingSearch";
import { SettingsSearch, SearchResults } from "./SettingsSearch";
import { SettingsContent } from "./SettingsContent";
import { PageList } from "./PageList";
import { SECTIONS, visiblePages } from "./pages";

/**
 * System Settings: a sidebar of pages and the selected page. Full screen on a phone, the
 * sidebar is the first screen and a page replaces it, with a back button.
 */
export function Settings() {
  const host = useAppHost();
  const phone = useMediaQuery("(max-width: 640px)");
  const stacked = host.layout === "screen" && phone;
  const requested = useSettingsRequest();
  const pages = visiblePages();
  const [query, setQuery] = useState("");
  const [target, setTarget] = useState<Destination | null>(requested.pageId && requested.anchor ? { pageId: requested.pageId, anchor: requested.anchor } : null);
  // Administrators start on General, members on Account.
  const home = pages.some((p) => p.id === "general") ? "general" : "account";
  const [pageId, setPageId] = useState<string | null>(requested.pageId ?? (stacked ? null : home));
  // A page asked for while Settings is already open (adjusting state during render, no effect).
  const [seenRequest, setSeenRequest] = useState(requested.seq);
  if (requested.seq !== seenRequest) {
    setSeenRequest(requested.seq);
    setPageId(requested.pageId);
    setTarget(requested.pageId && requested.anchor ? { pageId: requested.pageId, anchor: requested.anchor } : null);
    setQuery("");
  }
  const [sidebarOpen, setSidebarOpen, toggleSidebar] = useSidebarOpen("settings");
  // In a window the toggle lives in the title bar; full screen, the header brings the sidebar back.
  const titleSlot = useTitleSlot();
  const page = pages.find((p) => p.id === pageId) ?? (stacked ? undefined : pages.find((p) => p.id === home));

  function navigate(id: string | null) {
    setTarget(null);
    setPageId(id);
  }
  const search = {
    query, setQuery, results: searchSettings(query),
    open: (result: Destination) => {
      setTarget({ pageId: result.pageId, anchor: result.anchor });
      setPageId(result.pageId);
      if (!stacked) setQuery("");
    },
  };

  const sidebar = (
    <Sidebar label={t("apps.settings")} header={!stacked && <SettingsSearch {...search} />}>
      {!stacked && query.trim() ? <SearchResults {...search} /> : <>
        <ProfileCard selected={!stacked && page?.id === "account"} onOpen={() => navigate("account")} />
        {SECTIONS.filter((section) => pages.some((p) => p.section === section.id)).map((section) => (
          <SidebarSection key={section.id} title={t(section.titleKey)}>
            {pages.filter((p) => p.section === section.id).map((p) => (
              <SidebarItem
                key={p.id}
                label={t(p.titleKey)}
                icon={<AppIcon icon={p.icon} tone={p.tone} size={28} />}
                selected={!stacked && p.id === page?.id}
                onSelect={() => navigate(p.id)}
              />
            ))}
          </SidebarSection>
        ))}
      </>}
    </Sidebar>
  );

  const leading = stacked ? (
    <IconButton label={t("common.back")} onClick={() => navigate(null)}>
      <ChevronLeft aria-hidden="true" />
    </IconButton>
  ) : sidebarOpen || titleSlot ? undefined : (
    <IconButton label={t("common.showSidebar")} pressed={false} onClick={toggleSidebar} variant="ghost">
      <PanelLeft aria-hidden="true" />
    </IconButton>
  );

  return (
    <SplitView sidebar={sidebar} sidebarVisible={!stacked && sidebarOpen}
      onDismiss={() => setSidebarOpen(false)} dismissLabel={t("settings.toggleSidebar")} sidebarToggle={stacked ? undefined : { label: t("common.hideSidebar"), showLabel: t("common.showSidebar"), onToggle: toggleSidebar }}>
      {!page ? (
        <PageList onOpen={navigate} search={search} />
      ) : (
        <>
          <PageHeader leading={leading} eyebrow={t(SECTIONS.find((s) => s.id === page.section)?.titleKey ?? "apps.settings")} title={t(page.titleKey)} />
          <SettingsContent key={page.id} page={page} target={target} />
        </>
      )}
    </SplitView>
  );
}
