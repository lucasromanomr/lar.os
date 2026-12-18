import { Badge, IconButton, Menu, type BadgeTone } from "@/design";
import { CircleAlert, Code, Copy, Info, TriangleAlert, type IconComponent } from "@/design/icons";
import { locale, t } from "@/i18n";
import type { LevelFilter, LogGroup } from "./logRows";
import { logTarget, viewLevel } from "./logRows";
import { highlight } from "./logSearch";
import type { LogDates } from "./logTime";
import styles from "./LogRow.module.css";

const LEVELS: Record<Exclude<LevelFilter, "all">, { tone: BadgeTone; Icon: IconComponent }> = {
  error: { tone: "danger", Icon: CircleAlert },
  warn: { tone: "warning", Icon: TriangleAlert },
  info: { tone: "accent", Icon: Info },
  debug: { tone: "neutral", Icon: Code },
};
const number = new Intl.NumberFormat(locale);

function marked(text: string, query: string) {
  return highlight(text, query).map((part, i) =>
    // oxlint-disable-next-line react/no-array-index-key -- fragments have no identity of their own
    part.hit ? <mark key={i} className={styles.hit}>{part.text}</mark> : part.text,
  );
}

/** A timestamped output row, with metadata and a count when adjacent entries repeat. */
export function LogRow({ group, index, query, current, touch, formatTime, onCopy }: {
  group: LogGroup; index: number; query: string; current: boolean; touch: boolean;
  formatTime: LogDates["time"]; onCopy: () => void;
}) {
  const { line, start, end, lastAt } = group;
  const at = formatTime(line.at);
  const last = formatTime(lastAt);
  const level = viewLevel(line);
  const { tone, Icon } = LEVELS[level];
  const target = logTarget(line);
  const short = target.split("::").at(-1) ?? target;
  const needle = query.trim().toLowerCase();
  const shown = needle && !short.toLowerCase().includes(needle) && target.toLowerCase().includes(needle) ? target : short;
  const count = end - start;
  const copyLabel = t("installed.logsCopyLine");
  return (
    <li className={styles.row} data-line={index} data-current={current || undefined} data-origin={line.origin}>
      <div className={styles.meta}>
        {at && <time className={styles.time} dateTime={line.at} title={at.full}>{at.clock}</time>}
        <Badge tone={tone} className={styles.level}>
          <Icon aria-hidden="true" />
          <span className={styles.levelText}>{t(`installed.logsLevel.${level}`)}</span>
        </Badge>
        {target && <span className={styles.target} title={target}>{marked(shown, query)}</span>}
        {line.origin === "system" && <Badge>{t("installed.logsSystem")}</Badge>}
      </div>
      <div className={styles.content}>
        <span className={styles.text}>{marked(line.text, query)}</span>
        {line.fields?.length ? <span className={styles.fields}>
          {line.fields.map(({ key, value }, i) =>
            // oxlint-disable-next-line react/no-array-index-key -- a log event can repeat field names
            <span key={i} className={styles.field}><strong>{marked(key, query)}</strong> {marked(value, query)}</span>,
          )}
        </span> : null}
      </div>
      <div className={styles.actions}>
        {count > 1 && <span title={at && last ? t("installed.logsRange", { first: at.full, last: last.full }) : undefined}>
          <Badge>{t("installed.logsRepeat", { count: number.format(count) })}</Badge>
        </span>}
        {touch ? <Menu align="end" items={[{ label: copyLabel, onSelect: onCopy }]} trigger={
          <IconButton label={t("installed.logsRowActions")} size="sm" variant="ghost" className={styles.touchCopy}><Copy aria-hidden="true" /></IconButton>
        } /> : <IconButton label={copyLabel} size="sm" variant="ghost" className={styles.copy} onClick={onCopy}><Copy aria-hidden="true" /></IconButton>}
      </div>
    </li>
  );
}
