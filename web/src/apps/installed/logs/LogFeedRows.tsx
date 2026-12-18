import { Fragment, type RefObject } from "react";
import { t } from "@/i18n";
import { LogRow } from "./LogRow";
import type { LogGroup } from "./logRows";
import type { LogDates } from "./logTime";
import styles from "./LogViewer.module.css";

type Props = {
  box: RefObject<HTMLDivElement | null>;
  onScroll: () => void;
  groups: readonly LogGroup[];
  base: number;
  target: number | undefined;
  query: string;
  touch: boolean;
  formatTime: LogDates["time"];
  onCopy: (group: LogGroup) => void;
};

/** The scrollable rows, separated by the user's local calendar day. */
export function LogFeedRows({ box, onScroll, groups, base, target, query, touch, formatTime, onCopy }: Props) {
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- the log scroll region needs keyboard focus
    <div ref={box} className={styles.box} role="region" tabIndex={0} aria-label={t("installed.logs")} onScroll={onScroll}>
      <ul className={styles.rows}>
        {groups.map((group, i) => (
          <Fragment key={base + group.start}>
            {group.day && group.day !== groups[i - 1]?.day && <li className={styles.day}>{group.day}</li>}
            <LogRow group={group} index={i} query={query} current={i === target} touch={touch} formatTime={formatTime}
              onCopy={() => onCopy(group)} />
          </Fragment>
        ))}
      </ul>
    </div>
  );
}
