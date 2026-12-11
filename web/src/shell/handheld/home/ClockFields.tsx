import { Trash2 } from "@/design/icons";
import { useMemo } from "react";
import { IconButton, ListGroup, ListRow, Segmented, Select } from "@/design";
import { t } from "@/i18n";
import { cityName } from "../../desktop/widgets/clock";
import { CLOCK_FACES, type HomeWidget, MAX_CITIES, type WidgetPatch } from "./widgetModel";
import styles from "./WidgetSettings.module.css";

/** Time zones the browser knows, as "Region/City"; empty where `Intl.supportedValuesOf` is missing. */
function zones(): string[] {
  try {
    return Intl.supportedValuesOf("timeZone");
  } catch {
    return [];
  }
}

const PICK = "";

/** A clock's face and its other cities (add from every time zone, remove one by one). */
export function ClockFields({ widget, onPatch }: { widget: HomeWidget; onPatch: (patch: WidgetPatch) => void }) {
  const cities = widget.cities ?? [];
  const options = useMemo(() => zones().map((zone) => ({ value: zone, label: zone.replaceAll("_", " ") })), []);
  const free = options.filter((option) => !cities.includes(option.value));
  return (
    <>
      <Segmented
        label={t("home.clock.face")}
        options={CLOCK_FACES.map((face) => ({ value: face, label: t(`home.clock.face.${face}`) }))}
        value={widget.face ?? "digital"}
        onChange={(face) => onPatch({ face })}
      />
      <ListGroup title={t("home.clock.cities")} footer={widget.size === "small" ? t("home.clock.citiesHint") : undefined}>
        {cities.map((zone) => (
          <ListRow
            key={zone}
            title={cityName(zone)}
            subtitle={zone.replaceAll("_", " ")}
            trailing={
              <IconButton size="sm" variant="ghost" label={t("home.clock.removeCity", { city: cityName(zone) })} onClick={() => onPatch({ cities: cities.filter((c) => c !== zone) })}>
                <Trash2 aria-hidden="true" />
              </IconButton>
            }
          />
        ))}
        {cities.length < MAX_CITIES && free.length > 0 && (
          <div className={styles.addCity}>
            <Select
              label={t("home.clock.addCity")}
              options={[{ value: PICK, label: t("home.clock.pickCity") }, ...free]}
              value={PICK}
              onChange={(zone) => zone !== PICK && onPatch({ cities: [...cities, zone] })}
            />
          </div>
        )}
      </ListGroup>
    </>
  );
}
