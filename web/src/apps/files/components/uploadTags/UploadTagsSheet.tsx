import { useRef, useState } from "react";
import { apiErrorText } from "@/api/errorKey";
import type { UploadTagRuleDto } from "@/api/generated/UploadTagRuleDto";
import { uploadTagsApi } from "@/api/uploadTags";
import { Button, EmptyState, IconButton, ListGroup, ListRow, LoadingView, Select, Sheet, SheetFooter, SheetPage, TextField } from "@/design";
import { CircleAlert, Plus, Tag, Trash2 } from "@/design/icons";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { TAG_COLORS } from "../../lib/tags";
import { DEFAULT_TAG, LIMIT, rulesForSave, type DraftRule } from "./rules";
import styles from "./UploadTags.module.css";

type Props = { path: string; onClose: () => void; onSaved: () => void };

function failure(error: unknown): string {
  return apiErrorText(error, { tags_unsupported: "files.autoTags.unsupported", invalid: "files.autoTags.invalid" }, "files.autoTags.failed");
}

export function UploadTagsSheet({ path, onClose, onSaved }: Props) {
  const { data, loading, reload } = useAsync(path, async () => {
    try {
      return { rules: await uploadTagsApi.load(path) };
    } catch (error) {
      return { error: failure(error) };
    }
  });
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()} title={t("files.autoTags.title")} closeLabel={t("common.close")}>
      <SheetPage active>
        <ListGroup>
          <ListRow leading={<Tag aria-hidden="true" />} title={path || t("files.home")} subtitle={t("files.autoTags.hint")} />
        </ListGroup>
        {loading ? <LoadingView label={t("common.loading")} /> :
          data?.rules ? <Editor key={path} path={path} initial={data.rules} onSaved={onSaved} /> :
          <EmptyState icon={CircleAlert} title={data?.error ?? t("files.autoTags.failed")} actions={<Button onClick={reload}>{t("common.retry")}</Button>} />}
      </SheetPage>
    </Sheet>
  );
}

function Editor({ path, initial, onSaved }: Omit<Props, "onClose"> & { initial: UploadTagRuleDto[] }) {
  const [rows, setRows] = useState<DraftRule[]>(() => initial.map((rule, id) => ({ ...rule, id })));
  const next = useRef(initial.length);
  const [name, setName] = useState(t("files.autoTags.example"));
  const [result, setResult] = useState<string>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const draft = rulesForSave(rows);
  const dirty = JSON.stringify(initial) !== JSON.stringify(draft);
  const change = (updated: DraftRule[]) => {
    setRows(updated);
    setResult(undefined);
    setError(undefined);
  };
  const update = (id: number, patch: Partial<UploadTagRuleDto>) => change(rows.map((r) => r.id === id ? { ...r, ...patch } : r));
  async function submit(mode: "preview" | "save") {
    if (!draft || busy) return;
    setBusy(true);
    setError(undefined);
    setResult(undefined);
    try {
      if (mode === "save") {
        await uploadTagsApi.save(path, draft);
        onSaved();
        return;
      }
      const match = await uploadTagsApi.preview(name, draft);
      const color = TAG_COLORS.find((c) => c === match);
      setResult(color ? t("files.autoTags.match", { tag: t(`files.tags.${color}`) }) : t("files.autoTags.none"));
    } catch (cause) {
      setError(failure(cause));
    } finally {
      setBusy(false);
    }
  }
  const colors = TAG_COLORS.map((color) => ({ value: color, label: t(`files.tags.${color}`) }));
  return (
    <>
      <div className={styles.editor}>
        {rows.map((row, index) => (
          <div key={row.id} className={styles.rule}>
            <TextField label={t("files.autoTags.extension")} autoCapitalize="none" spellCheck={false} value={row.extension}
              placeholder={t("files.autoTags.placeholder")} disabled={busy} onChange={(e) => update(row.id, { extension: e.target.value })} />
            <Select label={t("files.autoTags.color")} value={row.color} options={colors} disabled={busy} onChange={(color) => update(row.id, { color })} />
            <IconButton label={t("files.autoTags.remove", { n: index + 1 })} disabled={busy}
              onClick={() => change(rows.filter((r) => r.id !== row.id))}><Trash2 aria-hidden="true" /></IconButton>
          </div>
        ))}
        {rows.length < LIMIT && <Button disabled={busy} icon={<Plus aria-hidden="true" />}
          onClick={() => change([...rows, { id: next.current++, extension: rows.length ? "" : "pdf", color: DEFAULT_TAG }])}>{t("files.autoTags.add")}</Button>}
        <p className={styles.hint}>{t(rows.length ? "files.autoTags.limit" : "files.autoTags.exampleRule")}</p>
        {!draft && <p role="alert" className={styles.error}>{t("files.autoTags.invalid")}</p>}
      </div>
      {rows.length > 0 && <div className={styles.editor}>
        <div className={styles.preview}>
          <TextField label={t("files.autoTags.sample")} value={name} disabled={busy}
            onChange={(e) => { setName(e.target.value); setResult(undefined); setError(undefined); }} />
          <Button disabled={busy || !draft || !name.trim()} onClick={() => void submit("preview")}>{t("files.autoTags.preview")}</Button>
        </div>
        <p role="status" className={styles.hint}>{result ?? t("files.autoTags.dryRun")}</p>
      </div>}
      <SheetFooter cancel={t("common.cancel")} start={error && <span role="alert" className={styles.error}>{error}</span>}>
        <Button variant="primary" disabled={busy || !draft || !dirty} onClick={() => void submit("save")}>{t("common.save")}</Button>
      </SheetFooter>
    </>
  );
}
