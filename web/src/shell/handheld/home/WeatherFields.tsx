import { MapPin } from "@/design/icons";
import { useEffect, useState } from "react";
import { type PlaceDto, weatherApi } from "@/api/weather";
import { ListGroup, ListRow, SearchField } from "@/design";
import { t } from "@/i18n";
import type { HomeWidget, WidgetPatch } from "./widgetModel";
import styles from "./WidgetSettings.module.css";

/** Waits this long after the last key before searching. */
const PAUSE = 350;

const where = (place: PlaceDto) => [place.region, place.country].filter(Boolean).join(", ");

/** The city of a weather widget: search by name, pick one of the places found. */
export function WeatherFields({ widget, onPatch }: { widget: HomeWidget; onPatch: (patch: WidgetPatch) => void }) {
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ query: string; places: PlaceDto[] | null }>({ query: "", places: [] });
  useEffect(() => {
    const text = query.trim();
    if (text.length < 2) return;
    let live = true;
    const timer = setTimeout(() => {
      weatherApi.places(text).then(
        (places) => live && setFound({ query: text, places }),
        () => live && setFound({ query: text, places: null }),
      );
    }, PAUSE);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query]);
  const current = found.query === query.trim() ? found.places : [];
  return (
    <ListGroup title={t("home.weather.city")} footer={t("home.weather.credit")}>
      {widget.place && <ListRow leading={<MapPin aria-hidden="true" />} title={widget.place.name} subtitle={t("home.weather.current")} />}
      <div className={styles.search}>
        <SearchField value={query} onChange={setQuery} placeholder={t("home.weather.search")} clearLabel={t("common.clear")} />
      </div>
      {current === null && <ListRow title={t("widgets.weather.unavailable")} />}
      {current?.map((place) => (
        <ListRow
          key={`${place.latitude},${place.longitude}`}
          title={place.name}
          subtitle={where(place)}
          onClick={() => {
            onPatch({ place: { name: place.name, latitude: place.latitude, longitude: place.longitude } });
            setQuery("");
          }}
        />
      ))}
    </ListGroup>
  );
}
