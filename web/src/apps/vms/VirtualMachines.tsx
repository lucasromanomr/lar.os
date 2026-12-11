import { useState } from "react";
import type { VmDto } from "@/api/generated/VmDto";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { EmptyState, ListGroup, LoadingView, PageHeader, Panel } from "@/design";
import { CircleAlert, Monitor } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { DeleteVmDialog } from "./DeleteVmDialog";
import { SupportCard } from "./SupportCard";
import { useVms } from "./useVms";
import styles from "./VirtualMachines.module.css";
import { VmRow } from "./VmRow";

const MiB = 1024 ** 2;

function hostLine(support: VmSupportDto): string {
  return t("vms.host", { arch: support.arch, cpus: support.cpus, memory: formatBytes(support.memoryMib * MiB, locale) });
}

/** The Virtual Machines app: what the host supports and the machines it runs. */
export function VirtualMachines() {
  const model = useVms();
  const [deleting, setDeleting] = useState<VmDto | null>(null);
  const data = model.data;
  if (!data) {
    return (
      <Panel>
        {model.failed ? <EmptyState icon={CircleAlert} title={t("vms.loadFailed")} /> : <LoadingView label={t("vms.loading")} />}
      </Panel>
    );
  }
  const { support, machines } = data;
  return (
    <Panel>
      <div className={styles.page}>
        <PageHeader title={t("apps.vms")} subtitle={hostLine(support)} />
        {!support.ready && <SupportCard support={support} />}
        {model.error && <p role="alert" className={styles.error}>{model.error}</p>}
        {support.ready && machines.length === 0 && (
          <EmptyState icon={Monitor} title={t("vms.empty")} description={t("vms.empty.hint")} />
        )}
        {machines.length > 0 && (
          <ListGroup>
            {machines.map((vm) => <VmRow key={vm.uuid} vm={vm} model={model} onDelete={() => setDeleting(vm)} />)}
          </ListGroup>
        )}
        {deleting && <DeleteVmDialog vm={deleting} model={model} onClose={() => setDeleting(null)} />}
      </div>
    </Panel>
  );
}
