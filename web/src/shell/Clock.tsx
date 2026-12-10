import { useEffect, useState } from "react";
import { locale } from "../i18n";

const date = new Intl.DateTimeFormat(locale, { weekday: "short", day: "numeric", month: "short" });
const time = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" });

/** Menu bar clock: "Thu 10 Dec  14:32", in the browser's language. */
export function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 5_000);
    return () => clearInterval(timer);
  }, []);
  const day = date
    .formatToParts(now)
    .filter((p) => p.type !== "literal")
    .map((p) => p.value.replace(/\.$/, ""))
    .join(" ");
  return (
    <time dateTime={now.toISOString()}>
      <span>{day}</span>
      <span className="clock-time">{time.format(now)}</span>
    </time>
  );
}
