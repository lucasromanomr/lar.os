import { ChevronLeft, ChevronRight, PanelLeft } from "@/design/icons";
import { IconButton } from "@/design";
import { t } from "@/i18n";
import type { HistoryNav } from "../hooks/useHistoryNav";

export type NavButtonsProps = {
  nav: HistoryNav;
  onToggleSidebar: () => void;
  sidebarVisible: boolean;
  /** Small panels keep only Back, like iOS. */
  compact?: boolean;
};

/** Sidebar toggle plus back and forward through the visited folders. */
export function NavButtons({ nav, onToggleSidebar, sidebarVisible, compact }: NavButtonsProps) {
  return (
    <>
      <IconButton label={t("files.toggleSidebar")} variant="ghost" pressed={sidebarVisible} onClick={onToggleSidebar}>
        <PanelLeft aria-hidden="true" />
      </IconButton>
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
