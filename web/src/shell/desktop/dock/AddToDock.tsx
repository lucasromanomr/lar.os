import { visibleApps } from "@/apps/registry";
import { t } from "@/i18n";
import { useAppIcons } from "../../common/presence/useAppIcons";
import { AppPicker } from "./AppPicker";
import { DOCK_MAX, INSTALLED, putInDock, useKept } from "./dockStore";

/** Every app that is not in the Dock, system and installed alike: a tap puts it at the end of the Dock. */
export function AddToDock({ onClose }: { onClose: () => void }) {
  const { kept } = useKept();
  const installed = useAppIcons() ?? [];
  const ids = [...visibleApps().map((app) => app.id), ...installed.map((icon) => `${INSTALLED}${icon.appId}`)].filter((id) => !kept.includes(id));
  const full = kept.length >= DOCK_MAX;
  return (
    <AppPicker
      title={t("dock.addAppsTitle")}
      description={full ? t("dock.full") : undefined}
      ids={ids}
      empty={t("dock.allIn")}
      disabled={full}
      onPick={(id) => putInDock(id)}
      onClose={onClose}
    />
  );
}
