# Weather

## Goal

A desktop and home screen widget with the weather at a city the user picks: the temperature and
sky now, today's high and low, the next hours and the next days.

## Behaviour

- The widget has no city at first and asks for one. In its settings the user types a city name
  (at least 2 characters); after a short pause the server searches for places with that name,
  in the interface language, and the user picks one. The widget keeps the place's name and its
  coordinates, nothing else.
- Small: temperature, sky, high and low. Wide: also the next six hours. Large: also the next six
  days with the chance of rain. "Feels like, humidity and wind" is a detail that is off by default.
- Hours and days read in the place's own time zone, not the browser's.
- Temperatures are in °C and wind in km/h.
- When the weather service can't be reached the widget says so and tries again at the next round.

## Source and privacy

- The data comes from [Open-Meteo](https://open-meteo.com), which needs no key and is free for
  non-commercial use. Its data is CC BY 4.0, so the city settings show the credit.
- Only the server talks to Open-Meteo (`/api/v1/weather/forecast` and `/api/v1/weather/places`),
  so browsers never reach a third party and the site's CSP stays closed.
- Coordinates are rounded to two decimals (about 1 km) before they leave the server.
- Forecasts are kept in memory for 15 minutes per rounded point (at most 32 points), so many
  widgets and browsers showing the same city make one request per quarter hour. The widget asks
  every 15 minutes while it is on screen.

## Rules and edge cases

- A latitude outside ±90 or a longitude outside ±180 is refused with `weather_bad_coordinates`.
- A search shorter than 2 or longer than 60 characters is refused with `weather_bad_query`.
- A failure or timeout (8 s) of the service answers `503 weather_unavailable`. Answers larger than
  256 KB are treated as failures.
- Hours or days the service sends with missing values are skipped; places with impossible
  coordinates are dropped.
- The weather codes (WMO) are grouped into eight conditions: clear, partly cloudy, cloudy, fog,
  drizzle, rain, snow and thunderstorm; each has a day and, where it matters, a night icon.
