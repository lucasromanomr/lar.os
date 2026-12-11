import { createElement } from "react";
import { Droplet, Wind } from "@/design/icons";
import { weatherApi } from "@/api/weather";
import type { ForecastDto } from "@/api/generated/ForecastDto";
import { locale, t } from "@/i18n";
import type { HomeWidget, WeatherPlace } from "../../handheld/home/widgetModel";
import { useNow } from "../../common/useNow";
import { Widget } from "./Widget";
import { conditionIcon, conditionOf, degrees, upcomingHours, weekday } from "./weather";
import { usePolled } from "./server/usePolled";
import styles from "./Weather.module.css";

/** Forecasts change slowly; the server keeps each for 15 minutes too. */
const EVERY = 15 * 60_000;

/** The picture of a condition, named for screen readers unless `decorative`. */
function ConditionIcon({ condition, isDay, className, decorative }: { condition: string; isDay: boolean; className?: string; decorative?: boolean }) {
  const label = decorative ? { "aria-hidden": true } : { "aria-label": t(`widgets.weather.${conditionOf(condition)}`) };
  return createElement(conditionIcon(condition, isDay), { className, ...label });
}

function Hours({ forecast, now, count }: { forecast: ForecastDto; now: Date; count: number }) {
  const hour = new Intl.DateTimeFormat(locale, { hour: "numeric", timeZone: forecast.timezone });
  return (
    <ul className={styles.hours} aria-label={t("home.info.hourly")}>
      {upcomingHours(forecast.hours, now, count).map((h, i) => {
        return (
          <li key={h.at} className={styles.hour}>
            <span className={styles.hourLabel}>{i === 0 ? t("widgets.weather.now") : hour.format(new Date(h.at))}</span>
            <ConditionIcon condition={h.condition} isDay={h.isDay} />
            <span className={styles.hourTemp}>{degrees(h.temperatureC)}</span>
          </li>
        );
      })}
    </ul>
  );
}

function Days({ forecast }: { forecast: ForecastDto }) {
  return (
    <ul className={styles.days} aria-label={t("home.info.daily")}>
      {forecast.days.slice(0, 6).map((d, i) => {
        return (
          <li key={d.date} className={styles.day}>
            <span className={styles.dayName}>{i === 0 ? t("widgets.weather.today") : weekday(d.date, locale)}</span>
            <ConditionIcon condition={d.condition} isDay />
            <span className={styles.rain}>{d.precipitationPercent ? `${d.precipitationPercent}%` : ""}</span>
            <span className={styles.range}>
              <span className={styles.min}>{degrees(d.minC)}</span> {degrees(d.maxC)}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function Forecast({ widget, place }: { widget: HomeWidget; place: WeatherPlace }) {
  const { data, failed } = usePolled(`weather:${place.latitude},${place.longitude}`, () => weatherApi.forecast(place.latitude, place.longitude), EVERY);
  const now = useNow();
  if (!data) return <p className={styles.note}>{failed ? t("widgets.weather.unavailable") : "—"}</p>;
  const c = data.current;
  const today = data.days[0];
  const has = (key: "hourly" | "daily" | "details") => widget.info.includes(key);
  return (
    <div className={styles.weather} data-size={widget.size}>
      <div className={styles.now}>
        <p className={styles.temp}>{degrees(c.temperatureC)}</p>
        <div className={styles.summary}>
          <ConditionIcon condition={c.condition} isDay={c.isDay} className={styles.icon} decorative />
          <p className={styles.condition}>{t(`widgets.weather.${conditionOf(c.condition)}`)}</p>
          {today && <p className={styles.note}>{t("widgets.weather.range", { max: degrees(today.maxC), min: degrees(today.minC) })}</p>}
        </div>
      </div>
      {has("details") && (
        <p className={styles.details}>
          {t("widgets.weather.feels", { temp: degrees(c.feelsLikeC) })} · <Droplet aria-hidden="true" /> {c.humidityPercent}% · <Wind aria-hidden="true" /> {Math.round(c.windKmh)} km/h
        </p>
      )}
      {has("hourly") && widget.size !== "small" && <Hours forecast={data} now={now} count={6} />}
      {has("daily") && widget.size === "large" && <Days forecast={data} />}
    </div>
  );
}

/** The weather at the city the widget is set to: now, the next hours (wide) and days (large). */
export function WeatherWidget({ widget }: { widget: HomeWidget }) {
  return (
    <Widget icon={conditionIcon("partlyCloudy", true)} tone="blue" title={widget.place?.name ?? t("widgets.weather")}>
      {widget.place ? <Forecast widget={widget} place={widget.place} /> : <p className={styles.note}>{t("widgets.weather.pick")}</p>}
    </Widget>
  );
}
