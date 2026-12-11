import { Clock } from "@/design/icons";
import { locale, t } from "@/i18n";
import type { HomeWidget } from "../../handheld/home/widgetModel";
import { useNow } from "../../common/useNow";
import { AnalogClock } from "./AnalogClock";
import { cityName, offsetLabel } from "./clock";
import { Widget } from "./Widget";
import styles from "./Clock.module.css";

const timeFormat = (seconds: boolean, zone?: string) => new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit", second: seconds ? "2-digit" : undefined, timeZone: zone });
const dateFormat = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long" });

function Cities({ now, zones }: { now: Date; zones: readonly string[] }) {
  return (
    <ul className={styles.cities} aria-label={t("widgets.clock.cities")}>
      {zones.map((zone) => (
        <li key={zone} className={styles.city}>
          <span className={styles.cityName}>{cityName(zone)}</span>
          <span className={styles.cityOffset}>{offsetLabel(now, zone)}</span>
          <span className={styles.cityTime}>{timeFormat(false, zone).format(now)}</span>
        </li>
      ))}
    </ul>
  );
}

/**
 * The local time, digital or on a clock face, with the date and, in a wide or large widget, the
 * time in up to three other cities. Ticks every second only while seconds are shown.
 */
export function ClockWidget({ widget }: { widget: HomeWidget }) {
  const has = (key: "date" | "seconds" | "cities") => widget.info.includes(key);
  const now = useNow(has("seconds") ? 1000 : 60_000);
  const zones = has("cities") && widget.size !== "small" ? (widget.cities ?? []) : [];
  const time = timeFormat(has("seconds")).format(now);
  const faceSize = widget.size === "large" ? 168 : widget.size === "wide" ? 104 : 84;
  return (
    <Widget icon={Clock} tone="graphite" title={t("widgets.clock")}>
      <div className={styles.clock} data-size={widget.size} data-face={widget.face ?? "digital"}>
        <div className={styles.local}>
          {widget.face === "analog" ? (
            <AnalogClock date={now} size={faceSize} seconds={has("seconds")} label={time} />
          ) : (
            <time className={styles.time} dateTime={now.toISOString()}>{time}</time>
          )}
          {has("date") && <p className={styles.date}>{dateFormat.format(now)}</p>}
        </div>
        {zones.length > 0 && <Cities now={now} zones={zones} />}
      </div>
    </Widget>
  );
}
