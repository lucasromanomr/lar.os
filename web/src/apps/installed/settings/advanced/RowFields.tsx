import type { PortProtocolDto } from "@/api/appJobs";
import { Select, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import type { EnvRow, LabelRow, ListKind, PortRow, RowsOf, VolumeRow } from "./rows";
import styles from "./Advanced.module.css";

type Props<K extends ListKind> = {
  kind: K;
  row: RowsOf[K];
  /** Services of the app; the picker shows only when there are several. */
  services: readonly string[];
  /** Shows variable values instead of dots. */
  reveal: boolean;
  onChange: (row: RowsOf[K]) => void;
};

const PROTOCOLS: readonly PortProtocolDto[] = ["tcp", "udp"];

/** The inputs of one entry of a ports, variables, folders or labels list. */
export function RowFields<K extends ListKind>({ kind, row, services, reveal, onChange }: Props<K>) {
  // Each kind's fields belong to its own row type, checked by the branches below.
  const set = (patch: object) => onChange({ ...row, ...patch } as RowsOf[K]);
  const text = (key: string, label: string, value: string, extra: { numeric?: boolean; secret?: boolean } = {}) => (
    <TextField
      key={key}
      label={label}
      className={styles.field}
      value={value}
      spellCheck={false}
      autoComplete="off"
      type={extra.secret && !reveal ? "password" : "text"}
      inputMode={extra.numeric ? "numeric" : undefined}
      onChange={(e) => set({ [key]: e.currentTarget.value })}
    />
  );
  const service =
    services.length > 1 ? (
      <Select
        key="service"
        className={styles.field}
        label={t("installed.advanced.service")}
        options={services.map((s) => ({ value: s, label: s }))}
        value={row.service}
        onChange={(s) => set({ service: s })}
      />
    ) : null;

  if (kind === "ports") {
    const p = row as PortRow;
    return (
      <>
        {service}
        {text("containerPort", t("installed.advanced.containerPort"), p.containerPort, { numeric: true })}
        <Select
          className={styles.field}
          label={t("installed.advanced.protocol")}
          options={PROTOCOLS.map((value) => ({ value, label: value.toUpperCase() }))}
          value={p.protocol}
          onChange={(protocol) => set({ protocol })}
        />
        {text("hostPort", t("installed.advanced.hostPort"), p.hostPort, { numeric: true })}
      </>
    );
  }
  if (kind === "env") {
    const e = row as EnvRow;
    return (
      <>
        {service}
        {text("name", t("installed.advanced.envName"), e.name)}
        {text("value", t("installed.advanced.envValue"), e.value, { secret: true })}
      </>
    );
  }
  if (kind === "volumes") {
    const v = row as VolumeRow;
    return (
      <>
        {service}
        {text("hostPath", t("installed.advanced.hostPath"), v.hostPath)}
        {text("containerPath", t("installed.advanced.containerPath"), v.containerPath)}
        <span className={styles.toggle}>
          <span className={styles.toggleText}>{t("installed.advanced.readOnly")}</span>
          <Toggle label={t("installed.advanced.readOnly")} checked={v.readOnly} onChange={(readOnly) => set({ readOnly })} />
        </span>
      </>
    );
  }
  const l = row as LabelRow;
  return (
    <>
      {service}
      {text("key", t("installed.advanced.labelKey"), l.key)}
      {text("value", t("installed.advanced.labelValue"), l.value)}
    </>
  );
}
