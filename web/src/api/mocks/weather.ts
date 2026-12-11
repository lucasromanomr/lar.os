// Mock of `/api/v1/weather`: a mild, partly cloudy day with rain on the way, and a few cities to search.
import type { ForecastDto } from "../generated/ForecastDto";
import type { PlaceDto } from "../generated/PlaceDto";
import { json, type MockRoute } from "./respond";

const HOUR = 3_600_000;
const CONDITIONS = ["partlyCloudy", "partlyCloudy", "cloudy", "rain", "drizzle", "clear"] as const;

const PLACES: PlaceDto[] = [
  { name: "São Paulo", region: "São Paulo", country: "Brasil", latitude: -23.55, longitude: -46.64 },
  { name: "Rio de Janeiro", region: "Rio de Janeiro", country: "Brasil", latitude: -22.91, longitude: -43.18 },
  { name: "Lisboa", region: "Lisboa", country: "Portugal", latitude: 38.72, longitude: -9.14 },
  { name: "San Francisco", region: "California", country: "United States", latitude: 37.77, longitude: -122.42 },
];

function forecast(): ForecastDto {
  const start = Math.floor(Date.now() / HOUR) * HOUR;
  const hours = Array.from({ length: 24 }, (_, i) => {
    const at = new Date(start + i * HOUR);
    const hour = at.getHours();
    return { at: at.toISOString(), temperatureC: 22 + 5 * Math.sin(((hour - 9) / 24) * 2 * Math.PI), condition: CONDITIONS[Math.floor(i / 4)] ?? "clear", isDay: hour >= 6 && hour < 18 };
  });
  const days = Array.from({ length: 7 }, (_, i) => {
    const date = new Date(start + i * 24 * HOUR).toISOString().slice(0, 10);
    return { date, minC: 16 + (i % 3), maxC: 26 + ((i * 2) % 5), condition: CONDITIONS[i % CONDITIONS.length] ?? "clear", precipitationPercent: [10, 30, 80, 60, 0, 20, 5][i] ?? null };
  });
  return {
    timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    current: { temperatureC: hours[0]?.temperatureC ?? 22, feelsLikeC: (hours[0]?.temperatureC ?? 22) + 1, humidityPercent: 62, windKmh: 11.2, condition: "partlyCloudy", isDay: true },
    hours,
    days,
  };
}

/** Answers the weather routes. */
export const weatherMock: MockRoute = (_method, url) => {
  const path = url.pathname.replace(/^\/api\/v1\/weather/, "");
  if (path === url.pathname) return undefined;
  if (path === "/forecast") return json(200, forecast());
  if (path === "/places") {
    const q = (url.searchParams.get("q") ?? "").toLowerCase();
    return json(200, PLACES.filter((p) => p.name.toLowerCase().includes(q)));
  }
  return undefined;
};
