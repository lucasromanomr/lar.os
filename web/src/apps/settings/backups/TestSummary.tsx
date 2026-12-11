import type { PlanDto } from "@/api/generated/PlanDto";
import { ListGroup, ListRow } from "@/design";
import { locale, t } from "@/i18n";
import { subjectLabel, testText } from "./backupText";

type Props = {
  plan: PlanDto;
  /** The test is running now. */
  testing: boolean;
  appNames: ReadonlyMap<string, string>;
};

/** The plan's restore test: running, never run, or how the last one went and what it found. */
export function TestSummary({ plan, testing, appNames }: Props) {
  const test = plan.lastTest;
  const footer = plan.settings.restoreTest ? t("settings.backups.test.monthly") : t("settings.backups.test.off");
  // Older records also set `restored` when the restore itself failed.
  const restored = test?.restored && (test.passed || test.code === "backup_test_stale_items")
    ? t("settings.backups.test.restored", { item: subjectLabel(test.restored, appNames) })
    : undefined;
  return (
    <ListGroup title={t("settings.backups.test.title")} footer={footer}>
      {testing && <ListRow title={t("settings.backups.test.running")} />}
      {!testing && !test && <ListRow title={t("settings.backups.test.never")} />}
      {!testing && test && <ListRow title={testText(test, locale)} subtitle={restored} trailing={test.passed ? "✓" : "✕"} />}
      {!testing && test?.stale.map((item) => (
        <ListRow key={`${item.kind}:${item.name}`} title={subjectLabel(item, appNames)} subtitle={t("settings.backups.test.stale")} trailing="✕" />
      ))}
    </ListGroup>
  );
}
