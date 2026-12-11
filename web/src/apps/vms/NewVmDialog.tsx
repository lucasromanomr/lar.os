import { useState } from "react";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { vmsApi } from "@/api/vms";
import { Button, Dialog } from "@/design";
import { t } from "@/i18n";
import { NewVmFields } from "./NewVmFields";
import { canSend, defaults, type NewVmForm, type SourceKind, toRequest } from "./newVmForm";
import type { VmsModel } from "./useVms";
import styles from "./VirtualMachines.module.css";

type Props = { support: VmSupportDto; model: VmsModel; onClose: () => void };

/** Makes a machine from Home Assistant OS or an ISO in Files; it then shows in the list with its progress. */
export function NewVmDialog({ support, model, onClose }: Props) {
  const [form, setForm] = useState<NewVmForm>(() => defaults(support, "homeAssistant"));
  const change = (next: Partial<NewVmForm>) => setForm((f) => ({ ...f, ...next }));
  const pickSource = (source: SourceKind) => setForm({ ...defaults(support, source), name: source === form.source ? form.name : defaults(support, source).name });
  const create = async () => {
    if (await model.run("create", () => vmsApi.create(toRequest(form)))) onClose();
  };
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("vms.new.title")} description={t("vms.new.hint")}
      actions={<>
        <Button onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" disabled={!canSend(form) || model.busy !== null} onClick={() => void create()}>
          {t("vms.new.create")}
        </Button>
      </>}>
      <NewVmFields support={support} form={form} onChange={change} onSource={pickSource} />
      {model.error && <p role="alert" className={styles.error}>{model.error}</p>}
    </Dialog>
  );
}
