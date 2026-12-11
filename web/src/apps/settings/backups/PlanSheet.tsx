import { useCallback } from "react";
import { backupsApi } from "@/api/backups";
import type { PlanDto } from "@/api/generated/PlanDto";
import { Sheet } from "@/design";
import { t } from "@/i18n";
import { useResource } from "../useResource";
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
  onRestore: (choice: RestoreChoice) => void;
};

/** One plan up close: how its last run went and the copies it can restore. */
export function PlanSheet({ plan, busy, testing, appNames, onClose, onRestore }: Props) {
  const snapshots = useResource(useCallback(() => backupsApi.snapshots(plan.id), [plan.id]));
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()} title={plan.settings.name}
      description={t("settings.backups.sheetHint", { folder: plan.folder })} closeLabel={t("common.close")}>
      <div className={styles.sheetBody}>
        {plan.lastRun && <RunItems run={plan.lastRun} appNames={appNames} />}
        <TestSummary plan={plan} testing={testing} appNames={appNames} />
        <SnapshotList snapshots={snapshots.data} failed={snapshots.failed} busy={busy} appNames={appNames} onRestore={onRestore} />
      </div>
    </Sheet>
  );
}
