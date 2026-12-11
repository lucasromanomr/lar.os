import type { VmNetworkDto } from "@/api/generated/VmNetworkDto";
import type { VmSupportDto } from "@/api/generated/VmSupportDto";
import { Segmented, Select, TextField } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { memoryChoices, type NewVmForm, type SourceKind } from "./newVmForm";
import styles from "./VirtualMachines.module.css";

type Props = {
  support: VmSupportDto;
  form: NewVmForm;
  onChange: (next: Partial<NewVmForm>) => void;
  onSource: (source: SourceKind) => void;
};

const MiB = 1024 ** 2;

/** The fields of the New Machine form. */
export function NewVmFields({ support, form, onChange, onSource }: Props) {
  const cores = Array.from({ length: support.cpus }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }));
  const memory = memoryChoices(support).map((mib) => ({ value: String(mib), label: formatBytes(mib * MiB, locale) }));
  const networks: { value: VmNetworkDto; label: string }[] = [
    { value: "home", label: t("vms.network.home") },
    { value: "private", label: t("vms.network.private") },
  ];
  const networkHint = form.network === "home"
    ? (support.homeInterface ? t("vms.network.home.hint", { interface: support.homeInterface }) : t("vms.network.home.wifi"))
    : t("vms.network.private.hint");
  return (
    <div className={styles.form}>
      <Segmented label={t("vms.new.source")} value={form.source} onChange={onSource}
        options={[{ value: "homeAssistant", label: t("vms.source.homeAssistant") }, { value: "iso", label: t("vms.source.iso") }]} />
      <p className={styles.muted}>{t(form.source === "iso" ? "vms.source.iso.hint" : "vms.source.homeAssistant.hint")}</p>
      {form.source === "iso" && (
        <TextField label={t("vms.new.isoPath")} placeholder="isos/debian-13.iso" value={form.isoPath}
          onChange={(e) => onChange({ isoPath: e.target.value })} />
      )}
      <TextField label={t("vms.new.name")} value={form.name} maxLength={48} autoCapitalize="off" spellCheck={false}
        onChange={(e) => onChange({ name: e.target.value })} />
      <div className={styles.row}>
        <Select label={t("vms.new.cores")} options={cores} value={form.vcpus} onChange={(vcpus) => onChange({ vcpus })} />
        <Select label={t("vms.new.memory")} options={memory} value={form.memoryMib} onChange={(memoryMib) => onChange({ memoryMib })} />
        <TextField label={t("vms.new.disk")} inputMode="numeric" value={form.diskGib}
          onChange={(e) => onChange({ diskGib: e.target.value.replace(/\D/g, "") })} />
      </div>
      <Segmented label={t("vms.new.network")} value={form.network} options={networks}
        onChange={(network) => onChange({ network })} />
      <p className={styles.muted}>{networkHint}</p>
    </div>
  );
}
