import { Boxes } from "@/design/icons";
import { appsApi } from "@/api/apps";
import type { AppUsageDto } from "@/api/generated/AppUsageDto";
import { Sparkline, cx } from "@/design";
import { locale, t } from "@/i18n";
import { PresenceIcon } from "@/lib/appJobs/PresenceIcon";
import { formatBytes, formatPercent, formatRate } from "@/lib/format";
import type { HomeWidget } from "../../../handheld/home/widgetModel";
import { iconFacts, useAppIcons } from "../../../common/presence/useAppIcons";
import { Widget } from "../Widget";
import { appRates, moodOf } from "./serverWidgets";
import { usePolled } from "./usePolled";
import styles from "./Server.module.css";

/** Seconds between two readings of the app's usage. */
const EVERY = 5;

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className={styles.stat}>
      <span className={styles.statLabel}>{label}</span>
      <span className={styles.statValue}>{value}</span>
    </div>
  );
}

function Stats({ widget, app }: { widget: HomeWidget; app: string }) {
  const { samples } = usePolled<AppUsageDto>(`app:${app}`, () => appsApi.stats(app), EVERY * 1000, 30);
  const now = samples.at(-1);
  const rates = appRates(samples.at(-2), now, EVERY);
  const has = (key: "cpu" | "memory" | "network") => widget.info.includes(key);
  const roomy = widget.size !== "small";
  return (
    <>
      {widget.size === "large" && samples.length > 1 && (
        <Sparkline className={styles.chart} series={[{ values: samples.map((s) => s.cpuPercent), color: "var(--accent)" }]} label={t("monitor.cpu")} height={120} />
      )}
      <div className={styles.stats}>
        {has("cpu") && <Stat label={t("monitor.cpu")} value={now ? formatPercent(now.cpuPercent, locale) : "—"} />}
        {has("memory") && <Stat label={t("home.info.memory")} value={now ? formatBytes(now.memoryBytes, locale) : "—"} />}
        {has("network") && roomy && <Stat label={t("monitor.download")} value={rates ? formatRate(rates.rx, locale) : "—"} />}
        {has("network") && roomy && <Stat label={t("monitor.upload")} value={rates ? formatRate(rates.tx, locale) : "—"} />}
      </div>
    </>
  );
}

/** One installed app: its state, CPU, memory and, with room, its network speed and a CPU chart. */
export function AppWidget({ widget }: { widget: HomeWidget }) {
  const entry = useAppIcons()?.find((e) => e.appId === widget.app);
  const facts = entry ? iconFacts(entry) : null;
  return (
    <Widget icon={Boxes} tone="indigo" title={facts?.name ?? t("widgets.app")} picture={facts?.src}
      renderIcon={facts ? (icon) => <PresenceIcon compact presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>{icon}</PresenceIcon> : undefined}>
      {facts && widget.app ? (
        <>
          <p className={cx(styles.footnote, styles.status)}>
            <span className={styles.dot} data-mood={moodOf(facts.presence)} />
            {t(`presence.${facts.presence}`)}
          </p>
          {!facts.ghost && <Stats widget={widget} app={widget.app} />}
        </>
      ) : (
        <p className={styles.footnote}>{t("widgets.app.pick")}</p>
      )}
    </Widget>
  );
}
