import { useState } from "react";
import type { PlanDto } from "@/api/generated/PlanDto";
import { AppIcon, Button, EmptyState, ListGroup, ListRow, LoadingView } from "@/design";
import { CircleAlert } from "@/design/icons";
import { t } from "@/i18n";
import pageStyles from "../Settings.module.css";
import { DeletePlanDialog, RestoreDialog } from "./ConfirmDialogs";
import { PlanDialog } from "./PlanDialog";
import { PlanSheet } from "./PlanSheet";
import { PlansGroup } from "./PlansGroup";
import { RecoveryGroup } from "./RecoveryGroup";
import { RestoreGroup } from "./RestoreGroup";
import type { RestoreChoice } from "./SnapshotList";
import { useBackups } from "./useBackups";
import styles from "./Backups.module.css";

type Open =
  | { kind: "none" }
  | { kind: "edit"; plan: PlanDto | null }
  | { kind: "delete"; plan: PlanDto }
  | { kind: "sheet"; plan: PlanDto }
  | { kind: "restore"; plan: PlanDto; choice: RestoreChoice };

/** Settings › Backups: plans, their last runs and copies, and restores. */
export function BackupsPage() {
  const { overview, apps, appNames, save, run, test, remove, restore } = useBackups();
  const [open, setOpen] = useState<Open>({ kind: "none" });
  const [runError, setRunError] = useState<string | null>(null);
  const close = () => setOpen({ kind: "none" });
  const closeOnSuccess = async (result: Promise<string | null>) => {
    const error = await result;
    if (!error) close();
    return error;
  };
  const data = overview.data;
  if (!data && overview.failed) {
    return <EmptyState icon={CircleAlert} title={t("common.loadFailed")}
      actions={<Button onClick={() => void overview.reload()}>{t("common.retry")}</Button>} />;
  }
  if (!data) return <LoadingView label={t("common.loading")} />;
  const current = (plan: PlanDto) => data.plans.find((p) => p.id === plan.id) ?? plan;

  return (
    <div className={pageStyles.page}>
      {!data.available && (
        <ListGroup>
          <ListRow leading={<AppIcon icon={CircleAlert} tone="orange" size={30} />} title={t("settings.backups.engineTitle")}
            subtitle={t("errors.backupEngineMissing")} />
        </ListGroup>
      )}
      <RecoveryGroup available={data.available} busy={data.busy} appNames={appNames}
        onStarted={() => void overview.reload()} />
      <PlansGroup plans={data.plans} busy={data.busy} available={data.available}
        onAdd={() => setOpen({ kind: "edit", plan: null })} onOpen={(plan) => setOpen({ kind: "sheet", plan })}
        onEdit={(plan) => setOpen({ kind: "edit", plan })} onDelete={(plan) => setOpen({ kind: "delete", plan })}
        onRun={(plan) => void run(plan).then(setRunError)} onTest={(plan) => void test(plan).then(setRunError)} />
      {runError && <p className={styles.error} role="alert">{runError}</p>}
      {data.restore && <RestoreGroup restore={data.restore} appNames={appNames} />}

      {open.kind === "edit" && (
        <PlanDialog plan={open.plan} apps={apps} onCancel={close} onSave={(form) => closeOnSuccess(save(form, open.plan))} />
      )}
      {open.kind === "delete" && (
        <DeletePlanDialog plan={open.plan} onCancel={close} onConfirm={() => closeOnSuccess(remove(open.plan))} />
      )}
      {open.kind === "sheet" && (
        <PlanSheet plan={current(open.plan)} busy={data.busy} testing={data.testingPlanId === open.plan.id} appNames={appNames} onClose={close} available={data.available}
          onRun={() => { close(); void run(open.plan).then(setRunError); }} onRestore={(choice) => setOpen({ kind: "restore", plan: open.plan, choice })} />
      )}
      {open.kind === "restore" && (
        <RestoreDialog choice={open.choice} appNames={appNames} onCancel={close}
          onConfirm={() => closeOnSuccess(restore(open.plan, open.choice))} />
      )}
    </div>
  );
}
