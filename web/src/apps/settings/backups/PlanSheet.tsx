import { useCallback } from "react";
import { backupsApi } from "@/api/backups";
import type { PlanDto } from "@/api/generated/PlanDto";
import { Button, Sheet } from "@/design";
import { t } from "@/i18n";
import { useResource } from "../useResource";
import { ReplicaGroup } from "./ReplicaGroup";
import { RunItems } from "./RunItems";
import { TestSummary } from "./TestSummary";
import { type RestoreChoice, SnapshotList } from "./SnapshotList";
import styles from "./Backups.module.css";

type Props = {
  plan: PlanDto;
  busy: boolean;
  /** Its restore test is running. */
  testing: boolean;
  appNames: ReadonlyMap<string, string>;
  onClose: () => void;
  onRun: () => void;
  available: boolean;
  onRestore: (choice: RestoreChoice) => void;
};

/** One plan up close: how its last run went and the copies it can restore. */
export function PlanSheet({ plan, busy, testing, appNames, onClose, onRun, available, onRestore }: Props) {
  const snapshots = useResource(useCallback(() => backupsApi.snapshots(plan.id), [plan.id]));
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()} title={plan.settings.name}
      description={t("settings.backups.sheetHint", { folder: plan.folder })} closeLabel={t("common.close")}>
      <div className={styles.sheetBody}>
        <Button onClick={onRun} disabled={busy || !available}>{t("settings.backups.runNow")}</Button>
        {plan.lastRun && <RunItems run={plan.lastRun} appNames={appNames} />}
        <ReplicaGroup key={plan.id} planId={plan.id} busy={busy} />
        <TestSummary plan={plan} testing={testing} appNames={appNames} />
        <SnapshotList planId={plan.id} snapshots={snapshots.data} failed={snapshots.failed} busy={busy} appNames={appNames} onRestore={onRestore} />
      </div>
    </Sheet>
  );
}
