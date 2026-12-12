import { useState } from "react";
import { Button, Card, TextField } from "@/design";
import { t } from "@/i18n";
import { albumQuery } from "./guides";
import styles from "./DeviceGuide.module.css";

/** Build a local search recipe for an indexed library. Never send private criteria to the directory. */
export function AlbumSearch() {
  const [from, start] = useState("");
  const [until, end] = useState("");
  const [label, tag] = useState("");
  const [result, setResult] = useState<{ value: string; ok: boolean }>();
  const query = albumQuery(from, until, label);
  const copy = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setResult({ value, ok: true });
    } catch {
      setResult({ value, ok: false });
    }
  };
  return (
    <Card className={styles.builder}>
      <div className={styles.fields}>
        <TextField type="date" label={t("devices.from")} value={from} onChange={(e) => start(e.target.value)} />
        <TextField type="date" label={t("devices.until")} min={from} value={until} onChange={(e) => end(e.target.value)} />
        <TextField label={t("devices.tag")} maxLength={64} value={label} onChange={(e) => tag(e.target.value)} />
      </div>
      {query ? <>
        <TextField label={t("devices.query")} readOnly value={query} onFocus={(e) => e.target.select()} />
        <Button size="sm" onClick={() => void copy(query)}>{t("apps.notes.copy")}</Button>
        {result?.value === query && <span role="status">{t(result.ok ? "apps.notes.copied" : "apps.notes.copyFailed")}</span>}
      </> : <p role="status">{t(from && until ? "devices.invalid" : "devices.range")}</p>}
    </Card>
  );
}
