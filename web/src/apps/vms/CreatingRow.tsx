import type { VmCreationDto } from "@/api/generated/VmCreationDto";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { vmsApi } from "@/api/vms";
import { AppIcon, Badge, Button, ListRow, ProgressBar } from "@/design";
import { Monitor } from "@/design/icons";
import { t } from "@/i18n";
import type { VmsModel } from "./useVms";
import styles from "./VirtualMachines.module.css";
import { creationText } from "./vmText";

type Props = { creation: VmCreationDto; model: VmsModel };

/** A machine on its way: what is happening, download progress, or why it failed. */
export function CreatingRow({ creation, model }: Props) {
  const failed = creation.stage === "failed";
  const why = failed ? apiErrorText(ruleError(creation.errorCode ?? "vm_create_failed", {}), {}, "vms.create.failed") : null;
  const percent = creation.percent;
  return (
    <ListRow
      leading={<AppIcon icon={Monitor} tone={failed ? "graphite" : "purple"} size={30} />}
      title={creation.name}
      subtitle={
        <span className={styles.progress}>
          <Badge tone={failed ? "danger" : "accent"} dot>{creationText(creation)}</Badge>
          {why && <span>{why}</span>}
          {percent !== null && !failed && <ProgressBar kind="accent" percent={percent} label={creationText(creation)} />}
        </span>
      }
      trailing={failed && (
        <Button size="sm" disabled={model.busy !== null}
          onClick={() => void model.run(`dismiss:${creation.name}`, () => vmsApi.dismiss(creation.name))}>
          {t("vms.create.dismiss")}
        </Button>
      )}
    />
  );
}
