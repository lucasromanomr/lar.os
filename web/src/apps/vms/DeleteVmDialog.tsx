import { useState } from "react";
import type { VmDto } from "@/api/generated/VmDto";
import { vmsApi } from "@/api/vms";
import { Button, Dialog, Toggle } from "@/design";
import { t } from "@/i18n";
import type { VmsModel } from "./useVms";
import styles from "./VirtualMachines.module.css";

type Props = { vm: VmDto; model: VmsModel; onClose: () => void };

/** Confirms deleting a stopped machine; its disks go too unless the owner keeps them. */
export function DeleteVmDialog({ vm, model, onClose }: Props) {
  const [keepDisks, setKeepDisks] = useState(false);
  const remove = async () => {
    if (await model.run(`delete:${vm.name}`, () => vmsApi.remove(vm.name, keepDisks))) onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("vms.delete.title", { name: vm.name })}
      description={t(keepDisks ? "vms.delete.hintKeep" : "vms.delete.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="danger" disabled={model.busy !== null} onClick={() => void remove()}>{t("vms.delete.confirm")}</Button>
      </>}>
      <label className={styles.keep}>
        <Toggle label={t("vms.delete.keepDisks")} checked={keepDisks} onChange={setKeepDisks} />
        {t("vms.delete.keepDisks")}
      </label>
    </Dialog>
  );
}
