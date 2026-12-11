import { ChevronLeft, ChevronRight, PanelLeft } from "@/design/icons";
import { IconButton } from "@/design";
import { t } from "@/i18n";
import type { HistoryNav } from "../hooks/useHistoryNav";

export type NavButtonsProps = {
  nav: HistoryNav;
  onToggleSidebar: () => void;
  sidebarVisible: boolean;
  /** Wide windows hide the sidebar from a button inside it, so this one shows only while it is hidden. */
  sidebarButton: boolean;
  /** Small panels keep only Back, like iOS. */
  compact?: boolean;
};

/** Sidebar toggle plus back and forward through the visited folders. */
export function NavButtons({ nav, onToggleSidebar, sidebarVisible, sidebarButton, compact }: NavButtonsProps) {
  return (
    <>
      {sidebarButton && (
        <IconButton label={t(sidebarVisible ? "files.toggleSidebar" : "common.showSidebar")} variant="ghost" pressed={sidebarVisible} onClick={onToggleSidebar}>
          <PanelLeft aria-hidden="true" />
        </IconButton>
      )}
      <IconButton label={t("files.back")} variant="ghost" disabled={!nav.canBack} onClick={nav.goBack}>
        <ChevronLeft aria-hidden="true" />
      </IconButton>
      {!compact && (
        <IconButton label={t("files.forward")} variant="ghost" disabled={!nav.canForward} onClick={nav.goForward}>
          <ChevronRight aria-hidden="true" />
        </IconButton>
      )}
    </>
  );
}
