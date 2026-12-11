import { useState } from "react";
import type { VmDto } from "@/api/generated/VmDto";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { Button, EmptyState, ListGroup, LoadingView, PageHeader, Panel } from "@/design";
import { CircleAlert, Monitor, Plus } from "@/design/icons";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { VmConsole } from "./console/VmConsole";
import { CreatingRow } from "./CreatingRow";
import { DeleteVmDialog } from "./DeleteVmDialog";
import { NewVmDialog } from "./NewVmDialog";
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
  const [adding, setAdding] = useState(false);
  const [viewing, setViewing] = useState<string | null>(null);
  const data = model.data;
  if (viewing) return <VmConsole name={viewing} onBack={() => setViewing(null)} />;
  if (!data) {
    return (
      <Panel>
        {model.failed ? <EmptyState icon={CircleAlert} title={t("vms.loadFailed")} /> : <LoadingView label={t("vms.loading")} />}
      </Panel>
    );
  }
  const { support, machines, creating } = data;
  const empty = machines.length === 0 && creating.length === 0;
  return (
    <Panel>
      <div className={styles.page}>
        <PageHeader title={t("apps.vms")} subtitle={hostLine(support)}
          actions={<Button variant="primary" icon={<Plus aria-hidden="true" />} disabled={!support.ready} onClick={() => setAdding(true)}>{t("vms.new")}</Button>} />
        {!support.ready && <SupportCard support={support} />}
        {model.error && !adding && <p role="alert" className={styles.error}>{model.error}</p>}
        {support.ready && empty && (
          <EmptyState icon={Monitor} title={t("vms.empty")} description={t("vms.empty.hint")} />
        )}
        {!empty && (
          <ListGroup>
            {creating.map((c) => <CreatingRow key={`new:${c.name}`} creation={c} model={model} />)}
            {machines.map((vm) => <VmRow key={vm.uuid} vm={vm} model={model} onDelete={() => setDeleting(vm)} onConsole={() => setViewing(vm.name)} />)}
          </ListGroup>
        )}
        {adding && <NewVmDialog support={support} model={model} onClose={() => setAdding(false)} />}
        {deleting && <DeleteVmDialog vm={deleting} model={model} onClose={() => setDeleting(null)} />}
      </div>
    </Panel>
  );
}
