import type { PlanDto } from "@/api/generated/PlanDto";
import { AppIcon, IconButton, ListGroup, ListRow, Menu } from "@/design";
import { Archive, Ellipsis, Plus } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatNext, formatWhen, runStateText } from "./backupText";

type Props = {
  plans: readonly PlanDto[];
  /** A run or restore is going on: nothing else can start. */
  busy: boolean;
  /** restic is installed. */
  available: boolean;
  onAdd: () => void;
  onRun: (plan: PlanDto) => void;
  onTest: (plan: PlanDto) => void;
  onOpen: (plan: PlanDto) => void;
  onEdit: (plan: PlanDto) => void;
  onDelete: (plan: PlanDto) => void;
};

/** The line under a plan: where its copies go and how its last run went. */
function planSubtitle(plan: PlanDto): string {
  const run = plan.lastRun;
  const last = run
    ? t("settings.backups.lastRun", { when: formatWhen(run.startedAt, locale), state: runStateText(run) })
    : t("settings.backups.neverRun");
  const next = plan.nextRun ? ` · ${t("settings.backups.nextRun", { when: formatNext(plan.nextRun, locale) })}` : !plan.settings.schedule.enabled ? ` · ${t("settings.backups.form.repeat.off")}` : "";
  return `${plan.folder} · ${last}${next}`;
}

/** Every backup plan: the row opens its copies; its menu backs up or tests now, edits or forgets it. */
export function PlansGroup({ plans, busy, available, onAdd, onRun, onTest, onOpen, onEdit, onDelete }: Props) {
  return (
    <ListGroup anchor="settings.backups.plans" title={t("settings.backups.plans")} footer={t("settings.backups.plansHint")}>
      {plans.map((plan) => (
        <ListRow key={plan.id} leading={<AppIcon icon={Archive} tone="green" size={30} />}
          title={plan.settings.name} subtitle={planSubtitle(plan)} onClick={() => onOpen(plan)}
          trailing={
            <Menu align="end" trigger={<IconButton label={t("settings.backups.more", { name: plan.settings.name })} size="sm" variant="ghost"><Ellipsis /></IconButton>}
                items={[
                  { label: t("settings.backups.runNow"), disabled: busy || !available, onSelect: () => onRun(plan) },
                  { label: t("settings.backups.testNow"), disabled: busy || !available || !plan.lastRun, onSelect: () => onTest(plan) },
                  { label: t("settings.backups.copies"), onSelect: () => onOpen(plan) },
                  { label: t("settings.backups.edit"), onSelect: () => onEdit(plan) },
                  { kind: "separator" },
                  { label: t("settings.backups.delete"), danger: true, disabled: busy, onSelect: () => onDelete(plan) },
                ]} />
          } />
      ))}
      <ListRow leading={<AppIcon icon={Plus} tone="blue" size={30} />} title={t("settings.backups.add")}
        onClick={available ? onAdd : undefined} />
    </ListGroup>
  );
}
