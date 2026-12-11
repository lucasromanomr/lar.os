// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type ForecastDto, weatherApi } from "@/api/weather";
import { WidgetView } from "../../handheld/home/WidgetView";
import { type HomeWidget, newWidget } from "../../handheld/home/widgetModel";

const place = { name: "Campinas", latitude: -22.91, longitude: -47.06 };
const soon = (h: number) => new Date(Date.now() + h * 3_600_000).toISOString();
const forecast: ForecastDto = {
  timezone: "UTC",
  current: { temperatureC: 24.4, feelsLikeC: 26.2, humidityPercent: 70, windKmh: 9.4, condition: "rain", isDay: true },
  hours: [0, 1, 2].map((h) => ({ at: soon(h), temperatureC: 20 + h, condition: "cloudy", isDay: true })),
  days: [
    { date: "2026-12-11", minC: 18, maxC: 29, condition: "thunderstorm", precipitationPercent: 80 },
    { date: "2026-12-12", minC: 17, maxC: 27, condition: "clear", precipitationPercent: null },
  ],
};
const draw = (patch: Partial<HomeWidget>) => render(<WidgetView widget={{ ...newWidget("weather", "w"), ...patch }} metrics={null} summary={null} />);

afterEach(() => vi.restoreAllMocks());

describe("WeatherWidget", () => {
  it("asks for a city until one is set", () => {
    const spy = vi.spyOn(weatherApi, "forecast");
    draw({});
    expect(screen.getByText("Choose a city in the widget's settings.")).toBeTruthy();
    expect(spy).not.toHaveBeenCalled();
  });

  it("shows now, the range and, when large, the hours and days", async () => {
    vi.spyOn(weatherApi, "forecast").mockResolvedValue(forecast);
    draw({ place, size: "large", info: ["hourly", "daily", "details"] });
    expect(screen.getByRole("region", { name: "Campinas" })).toBeTruthy();
    expect(await screen.findByText("24°")).toBeTruthy();
    expect(screen.getByText("Rain")).toBeTruthy();
    expect(screen.getByText("H 29° · L 18°")).toBeTruthy();
    expect(screen.getByText(/Feels like 26°/)).toBeTruthy();
    expect(screen.getByRole("list", { name: "Next hours" }).children).toHaveLength(3);
    expect(screen.getByText("Now")).toBeTruthy();
    expect(screen.getByRole("list", { name: "Next days" }).children).toHaveLength(2);
    expect(screen.getByText("80%")).toBeTruthy();
  });

  it("small: no hours, and says so when the service is down", async () => {
    vi.spyOn(weatherApi, "forecast").mockRejectedValue(new Error("503"));
    draw({ place });
    expect(await screen.findByText("Weather unavailable right now.")).toBeTruthy();
    expect(screen.queryByRole("list")).toBeNull();
  });
});
