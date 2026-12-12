import { Boxes, LayoutGrid } from "@/design/icons";
import { AppIcon } from "@/design";
import { t } from "@/i18n";
import { PresenceIcon } from "@/lib/appJobs/PresenceIcon";
import type { WidgetSize } from "../../../handheld/home/widgetModel";
import { type AppIconEntry, iconFacts, useAppIcons } from "../../../common/presence/useAppIcons";
import { Widget } from "../Widget";
import { type Mood, countMoods, moodOf } from "./serverWidgets";
import styles from "./Server.module.css";

const MOODS: readonly Mood[] = ["ok", "off", "busy", "bad"];
const ROWS: Record<WidgetSize, number> = { small: 0, wide: 3, large: 9 };

function Row({ entry }: { entry: AppIconEntry }) {
  const facts = iconFacts(entry);
  return (
    <li className={styles.row}>
      <PresenceIcon compact presence={facts.presence} progress={facts.progress} ghost={facts.ghost}>
        <AppIcon icon={Boxes} tone="indigo" size={22} src={facts.src} />
      </PresenceIcon>
      <span className={styles.rowName}>{facts.name}</span>
      <span className={styles.status}>
        <span className={styles.rowValue}>{t(`presence.${facts.presence}`)}</span>
        <span className={styles.dot} data-mood={moodOf(facts.presence)} />
      </span>
    </li>
  );
}

/** How many apps run, are stopped, busy or in trouble; with room, the apps themselves with their state. */
export function AppsWidget({ size }: { size: WidgetSize }) {
  const entries = useAppIcons();
  const counts = countMoods((entries ?? []).map((entry) => iconFacts(entry).presence));
  // Problems first, then busy, running and stopped, so trouble is what shows when the list is cut.
  const rank: Record<Mood, number> = { bad: 0, busy: 1, ok: 2, off: 3 };
  const listed = [...(entries ?? [])].sort((a, b) => rank[moodOf(iconFacts(a).presence)] - rank[moodOf(iconFacts(b).presence)]).slice(0, ROWS[size]);
  return (
    <Widget icon={LayoutGrid} tone="purple" title={t("widgets.apps")}>
      {entries === null ? (
        <p className={styles.big}>—</p>
      ) : entries.length === 0 ? (
        <p className={styles.footnote}>{t("widgets.apps.none")}</p>
      ) : (
        <>
          {listed.length > 0 && <ul className={styles.rows}>{listed.map((entry) => <Row key={entry.appId} entry={entry} />)}</ul>}
          <ul className={`${styles.rows} ${styles.bottom}`} aria-label={t("widgets.apps")}>
            {MOODS.filter((mood) => counts[mood] > 0 || mood === "ok").map((mood) => (
              <li key={mood} className={styles.status}>
                <span className={styles.dot} data-mood={mood} />
                <span className={styles.footnote}>{t(`widgets.apps.${mood}`, { n: counts[mood] })}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </Widget>
  );
}
