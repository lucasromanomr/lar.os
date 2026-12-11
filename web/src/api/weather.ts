// The weather widget's data (`/api/v1/weather`): the server asks the weather service, so the
// browser never calls it directly.
import { locale } from "@/i18n";
import { request } from "./client";
import type { ForecastDto } from "./generated/ForecastDto";
import type { PlaceDto } from "./generated/PlaceDto";

export type { ForecastDto, PlaceDto };

/** Typed calls of the weather feature. */
export const weatherApi = {
  /** Now, the next 24 hours and 7 days at a point; `503 weather_unavailable` when the service can't be reached. */
  forecast: (latitude: number, longitude: number) => request<ForecastDto>("GET", `/v1/weather/forecast?latitude=${latitude}&longitude=${longitude}`),
  /** Up to eight places named like `q`, best first, in the interface language where known. */
  places: (q: string) => request<PlaceDto[]>("GET", `/v1/weather/places?${new URLSearchParams({ q, lang: locale }).toString()}`),
};
