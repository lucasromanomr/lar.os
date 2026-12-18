import type { AppSettingsDto } from "@/api/appJobs";
import { locale, t } from "@/i18n";
import { portText } from "../serviceSettings";
import { parsePortNumber, rowError, type ListKind, type RowsOf } from "./rows";

type Entry = { service: string; title: string; row?: RowsOf[ListKind]; overridden?: boolean };

/** Read-only Compose entries. Copy only a valid target to the editor, never a variable or label value. */
export function composeEntries(settings: AppSettingsDto, kind: ListKind, rows: RowsOf[ListKind][]): Entry[] {
  if (kind === "ports") return settings.filePorts.map((p) => ({
    service: p.service,
    title: portText(p),
    overridden: rows.some((r) => "containerPort" in r && r.service === p.service && r.protocol === p.protocol && parsePortNumber(r.containerPort) === p.containerPort),
    row: settings.network === "host" || settings.fileServices?.some((s) => s.service === p.service && s.network === "host") ? undefined :
      { ...p, containerPort: String(p.containerPort), hostPort: String(p.hostPort) },
  }));
  return (settings.fileServices ?? []).flatMap(({ service, binds, env, labels }): Entry[] => {
    if (kind === "volumes") return binds.map(({ index, readOnly }) => ({
      service,
      title: t("installed.defaults.folder", {
        index: (index + 1).toLocaleString(locale),
        access: t(readOnly || settings.readOnly.includes(settings.binds[index] ?? "") ? "installed.advanced.readOnly" : "installed.defaults.writable"),
      }),
    }));
    return (kind === "env" ? env : labels).map((name) => {
      const row = kind === "env" ? { service, name, value: "" } : { service, key: name, value: "" };
      const overridden = rows.some((r) => r.service === service && (("name" in r && r.name === name) || ("key" in r && r.key === name)));
      return { service, title: name, overridden, row: rowError(kind, [row], 0) ? undefined : row };
    });
  });
}
