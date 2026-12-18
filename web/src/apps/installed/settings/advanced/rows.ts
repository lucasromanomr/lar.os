// Rows of the advanced settings lists (ports, variables, folders, labels) as the form edits
// them, the checks the server also makes, and how a list becomes a settings patch.
import type { AppSettingsDto, AppSettingsPatch, EnvOverrideDto, LabelOverrideDto, PortProtocolDto, VolumeOverrideDto } from "@/api/appJobs";
import type { MessageKey } from "@/i18n";

/** A port row: numbers stay text while typed. */
export type PortRow = { service: string; containerPort: string; protocol: PortProtocolDto; hostPort: string };
export type EnvRow = EnvOverrideDto;
export type VolumeRow = VolumeOverrideDto;
export type LabelRow = LabelOverrideDto;

/** The four lists and their row types. */
export type RowsOf = { ports: PortRow; env: EnvRow; volumes: VolumeRow; labels: LabelRow };
export type ListKind = keyof RowsOf;

/** Mirrors the server: at most this many entries of each kind. */
export const MAX_ROWS = 128;
const RESERVED_LABELS = ["com.docker.", "lar.", "io.lar."];

/** `list` with `row` in place of entry `index`. */
export function replaceAt<T>(list: readonly T[], index: number, row: T): T[] {
  return list.map((old, i) => (i === index ? row : old));
}

/** `list` without entry `index`. */
export function removeAt<T>(list: readonly T[], index: number): T[] {
  return list.filter((_, i) => i !== index);
}

/** A whole port number from 1 to 65535, or `null`. */
export function parsePortNumber(text: string): number | null {
  if (!/^\d{1,5}$/.test(text.trim())) return null;
  const port = Number(text.trim());
  return port >= 1 && port <= 65535 ? port : null;
}

/** Absolute, without `.`, `..` or empty parts. */
export function isCleanAbsolute(path: string): boolean {
  if (!path.startsWith("/") || path.length > 4096) return false;
  const rest = path.slice(1);
  return rest === "" || rest.split("/").every((part) => part !== "" && part !== "." && part !== "..");
}

/** The current lists of `settings` as rows. */
export function rowsOf(settings: AppSettingsDto): { [K in ListKind]: RowsOf[K][] } {
  return {
    ports: settings.ports.map((p) => ({ ...p, containerPort: String(p.containerPort), hostPort: String(p.hostPort) })),
    env: settings.env,
    volumes: settings.volumes,
    labels: settings.labels,
  };
}

/** A new, empty row for `service`. */
export function emptyRow<K extends ListKind>(kind: K, service: string): RowsOf[K] {
  const rows: RowsOf = {
    ports: { service, containerPort: "", protocol: "tcp", hostPort: "" },
    env: { service, name: "", value: "" },
    volumes: { service, hostPath: "", containerPath: "", readOnly: false },
    labels: { service, key: "", value: "" },
  };
  return rows[kind];
}

/** What is wrong with row `index` of `rows`, or `null`. Later duplicates are the ones marked. */
export function rowError<K extends ListKind>(kind: K, rows: readonly RowsOf[K][], index: number): MessageKey | null {
  const all = rows as readonly RowsOf[ListKind][];
  const row = all[index];
  if (!row) return null;
  const earlier = all.slice(0, index);
  switch (kind) {
    case "ports": {
      const p = row as PortRow;
      if (parsePortNumber(p.containerPort) === null || parsePortNumber(p.hostPort) === null) return "installed.advanced.error.port";
      const same = (o: PortRow) => parsePortNumber(o.hostPort) === parsePortNumber(p.hostPort) && o.protocol === p.protocol;
      if ((earlier as PortRow[]).some(same)) return "installed.advanced.error.portTwice";
      const target = (o: PortRow) => o.service === p.service && parsePortNumber(o.containerPort) === parsePortNumber(p.containerPort) && o.protocol === p.protocol;
      return (earlier as PortRow[]).some(target) ? "installed.advanced.error.twice" : null;
    }
    case "env": {
      const e = row as EnvRow;
      if (!/^[A-Za-z_][A-Za-z0-9_]{0,255}$/.test(e.name)) return "installed.advanced.error.envName";
      return (earlier as EnvRow[]).some((o) => o.service === e.service && o.name === e.name) ? "installed.advanced.error.twice" : null;
    }
    case "volumes": {
      const v = row as VolumeRow;
      if (!isCleanAbsolute(v.hostPath)) return "installed.advanced.error.hostPath";
      if (!isCleanAbsolute(v.containerPath) || v.containerPath === "/") return "installed.advanced.error.containerPath";
      return (earlier as VolumeRow[]).some((o) => o.service === v.service && o.containerPath === v.containerPath) ? "installed.advanced.error.twice" : null;
    }
    default: {
      const l = row as LabelRow;
      if (!/^[A-Za-z0-9._\-/]{1,256}$/.test(l.key)) return "installed.advanced.error.labelKey";
      if (RESERVED_LABELS.some((prefix) => l.key.toLowerCase().startsWith(prefix))) return "installed.advanced.error.labelReserved";
      return (earlier as LabelRow[]).some((o) => o.service === l.service && o.key === l.key) ? "installed.advanced.error.twice" : null;
    }
  }
}

/** Whether every row of the list can be saved. */
export function listValid<K extends ListKind>(kind: K, rows: readonly RowsOf[K][]): boolean {
  return rows.length <= MAX_ROWS && rows.every((_, i) => rowError(kind, rows, i) === null);
}

/** The PATCH that replaces the whole `kind` list with `rows` (which must be valid). */
export function listPatch<K extends ListKind>(kind: K, rows: readonly RowsOf[K][]): AppSettingsPatch {
  if (kind === "ports") {
    const ports = (rows as readonly PortRow[]).map((p) => ({
      service: p.service,
      protocol: p.protocol,
      containerPort: parsePortNumber(p.containerPort) ?? 0,
      hostPort: parsePortNumber(p.hostPort) ?? 0,
    }));
    return { ports };
  }
  return { [kind]: rows } as AppSettingsPatch;
}
