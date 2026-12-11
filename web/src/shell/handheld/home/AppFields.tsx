import { Select } from "@/design";
import { t } from "@/i18n";
import { iconFacts, useAppIcons } from "../../common/presence/useAppIcons";
import type { HomeWidget, WidgetPatch } from "./widgetModel";

const NONE = "";

/** Which installed app an app widget follows. */
export function AppFields({ widget, onPatch }: { widget: HomeWidget; onPatch: (patch: WidgetPatch) => void }) {
  const apps = (useAppIcons() ?? []).filter((entry) => entry.app !== null);
  const options = apps.map((entry) => ({ value: entry.appId, label: iconFacts(entry).name }));
  const known = options.some((option) => option.value === widget.app);
  return (
    <Select
      label={t("home.app.pick")}
      options={[...(known ? [] : [{ value: NONE, label: options.length ? t("home.app.choose") : t("widgets.apps.none") }]), ...options]}
      value={known ? (widget.app ?? NONE) : NONE}
      onChange={(app) => app !== NONE && onPatch({ app })}
      disabled={options.length === 0}
    />
  );
}
