import { visibleApps } from "@/apps/registry";
import { t } from "@/i18n";
import { useAppIcons } from "../../common/presence/useAppIcons";
import { AppPicker } from "../dock/AppPicker";
import { INSTALLED } from "../dock/dockStore";
import { onDesk, setOnDesk, useDesk } from "./deskStore";

/** Every app without an icon on the desktop (system apps, and installed apps taken off it): a tap puts it back. */
export function AddToDesk({ onClose }: { onClose: () => void }) {
  const desk = useDesk();
  const installed = useAppIcons() ?? [];
  const ids = [...visibleApps().map((app) => app.id), ...installed.map((icon) => `${INSTALLED}${icon.appId}`)].filter((id) => !onDesk(desk, id));
  return <AppPicker title={t("desktop.addIconsTitle")} ids={ids} empty={t("desktop.allIcons")} onPick={(id) => setOnDesk(id, true)} onClose={onClose} />;
}
