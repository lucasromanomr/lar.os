import type { RunDto } from "@/api/generated/RunDto";
import { ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { failureText, formatWhen, runStateText, subjectLabel } from "./backupText";

type Props = {
  run: RunDto;
  appNames: ReadonlyMap<string, string>;
};

/** How each item of a run went: what it added, why it failed, and what was left out. */
export function RunItems({ run, appNames }: Props) {
  const title = t("settings.backups.lastRun", { when: formatWhen(run.startedAt, locale), state: runStateText(run) });
  const footer = run.items.some((i) => i.skipped.length > 0) ? t("settings.backups.skippedHint") : undefined;
  return (
    <ListGroup title={title} footer={footer}>
      {run.items.length === 0 && <ListRow title={t("settings.backups.run.noItems")} />}
      {run.items.map((item) => {
        const result = item.ok
          ? t("settings.backups.item.added", { size: formatBytes(item.addedBytes, locale) })
          : failureText(item.code);
        const skipped = item.skipped.length > 0
          ? ` · ${t("settings.backups.item.skipped", { paths: item.skipped.join(", ") })}`
          : "";
        return (
          <ListRow key={`${item.subject.kind}:${item.subject.name}`} title={subjectLabel(item.subject, appNames)}
            subtitle={result + skipped} trailing={item.ok ? "✓" : "✕"} />
        );
      })}
    </ListGroup>
  );
}
