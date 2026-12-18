import { AppIcon } from "@/design";
import { JobIcon } from "@/lib/appJobs/PresenceIcon";
import { t } from "@/i18n";
import type { Command } from "./commands";
import styles from "./CommandPalette.module.css";

type Props = { id: string; command: Command; selected: boolean; onHover: () => void; onRun: () => void };

/** One search result: icon, title with an optional second line, and what kind of thing it is. */
export function ResultRow({ id, command, selected, onHover, onRun }: Props) {
  return (
    // Pointer only: the keyboard drives the list from the input (aria-activedescendant).
    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events
    <div id={id} role="option" tabIndex={-1} aria-selected={selected} className={styles.row} onPointerMove={onHover} onClick={onRun}>
      <JobIcon job={command.job}><AppIcon icon={command.icon} tone={command.tone} src={command.src} size={28} /></JobIcon>
      <span className={styles.text}>
        <span className={styles.title}>{command.title}</span>
        {command.subtitle && <span className={styles.subtitle}>{command.subtitle}</span>}
      </span>
      <span className={styles.kind}>{t(`palette.kind.${command.kind}`)}</span>
    </div>
  );
}
