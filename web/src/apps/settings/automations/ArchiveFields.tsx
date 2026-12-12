import { useCallback } from "react";
import { disksApi } from "@/api/disks";
import { filesApi } from "@/api/files";
import { Button, Select, TextField } from "@/design";
import { t } from "@/i18n";
import { useResource } from "../useResource";
import { archiveSource, eligibleDisks } from "./archive";
import type { AutomationForm } from "./rules";
import styles from "./Automations.module.css";

type Props = { form: AutomationForm; set: (change: Partial<AutomationForm>) => void };

function Source({ form: { source }, set }: Props) {
  const listing = useResource(useCallback(() => filesApi.list(source), [source]));
  const children = listing.data?.entries.filter((e) => e.kind === "dir" && archiveSource(e.path, true)).map((e) => e.path) ?? [];
  const parts = source ? source.split("/") : [];
  const parents = parts.map((_, i) => parts.slice(0, i + 1).join("/"));
  const choices = [...parents, ...children].map((value) => ({ value, label: value }));
  return (
    <>
      <Select label={t("settings.automations.archive.source")} value={source} onChange={(value) => set({ source: value })}
        options={[{ value: "", label: t("settings.automations.archive.root") }, ...choices]} />
      {!listing.data && !listing.failed && <p className={styles.hint} role="status">{t("common.loading")}</p>}
      {listing.failed && <Button size="sm" onClick={() => void listing.reload()}>{t("common.retry")}</Button>}
      {!archiveSource(source) && <p className={styles.hint}>{t("settings.automations.archive.allowed")}</p>}
    </>
  );
}

/** Keep disk information local to the dialog. Changing the source never changes the selected disk. */
export function ArchiveFields({ form, set }: Props) {
  const disks = useResource(disksApi.list);
  const eligible = eligibleDisks(disks.data?.disks ?? []);
  const choices = eligible.map(({ uuid, volume }) => ({ value: uuid, label: volume }));
  const loading = !disks.data && !disks.failed;
  return (
    <>
      <Source key={form.source} form={form} set={set} />
      <TextField label={t("settings.automations.archive.days")} inputMode="numeric" maxLength={4}
        value={form.age} onChange={(e) => set({ age: e.target.value })} />
      <Select label={t("settings.automations.archive.disk")} value={form.destination?.uuid ?? ""}
        options={[{ value: "", label: loading ? t("common.loading") : t("settings.automations.archive.select") }, ...choices]}
        disabled={!eligible.length} onChange={(uuid) => set({ destination: eligible.find((p) => p.uuid === uuid) ?? null })} />
      {!loading && !eligible.length && (
        <>
          <p className={styles.hint} role="status">{t("settings.automations.archive.noDisk")}</p>
          <Button size="sm" onClick={() => void disks.reload()}>{t("common.retry")}</Button>
        </>
      )}
      <p className={styles.hint}>{t("settings.automations.archive.retain")}</p>
    </>
  );
}
