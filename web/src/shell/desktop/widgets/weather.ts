// Pure helpers of the weather widget: the icon of a condition, the hours still ahead and how
// a day is named.
import { Cloud, CloudDrizzle, CloudFog, CloudLightning, CloudMoon, CloudRain, CloudSnow, CloudSun, type IconComponent, Moon, Sun } from "@/design/icons";
import type { HourForecastDto } from "@/api/generated/HourForecastDto";

/** Conditions the server sends; anything else reads as cloudy. */
export const CONDITIONS = ["clear", "partlyCloudy", "cloudy", "fog", "drizzle", "rain", "snow", "thunderstorm"] as const;
export type Condition = (typeof CONDITIONS)[number];

export const conditionOf = (raw: string): Condition => CONDITIONS.find((c) => c === raw) ?? "cloudy";

/** The picture of a condition; clear and partly cloudy skies show the moon at night. */
export function conditionIcon(raw: string, isDay: boolean): IconComponent {
  switch (conditionOf(raw)) {
    case "clear":
      return isDay ? Sun : Moon;
    case "partlyCloudy":
      return isDay ? CloudSun : CloudMoon;
    case "fog":
      return CloudFog;
    case "drizzle":
      return CloudDrizzle;
    case "rain":
      return CloudRain;
    case "snow":
      return CloudSnow;
    case "thunderstorm":
      return CloudLightning;
    default:
      return Cloud;
  }
}

/** The next `count` hours from `now` (the hour under way included). */
export function upcomingHours(hours: readonly HourForecastDto[], now: Date, count: number): HourForecastDto[] {
  const from = now.getTime() - 60 * 60 * 1000;
  return hours.filter((hour) => Date.parse(hour.at) > from).slice(0, count);
}

/** A whole number of degrees, as "24°". */
export const degrees = (celsius: number): string => `${Math.round(celsius)}°`;

/** The weekday of a `YYYY-MM-DD` date, short, in `locale`. */
export function weekday(date: string, locale: string): string {
  return new Intl.DateTimeFormat(locale, { weekday: "short", timeZone: "UTC" }).format(new Date(`${date}T12:00:00Z`));
}
