import { Plus, Trash2 } from "@/design/icons";
import { type CSSProperties, useRef, useState } from "react";
import type { AppSettingsDto } from "@/api/appJobs";
import { Button, IconButton, Section, SheetFooter, Toggle } from "@/design";
import { t } from "@/i18n";
import { ComposeEntries } from "./ComposeEntries";
import { RowFields } from "./RowFields";
import { emptyRow, listPatch, listValid, MAX_ROWS, removeAt, replaceAt, rowError, rowsOf, type ListKind, type RowsOf } from "./rows";
import { SaveFeedback } from "../SaveFeedback";
import { useSaveSettings } from "./useSaveSettings";
import styles from "./Advanced.module.css";

// Each row gets a key of its own, so removing one keeps the others' inputs in place.
let lastKey = 0;
const newKey = () => ++lastKey;

/** Widths of each kind's fields on a wide sheet, after the service column when there is one. */
const COLUMNS: Record<ListKind, string> = {
  ports: "minmax(0, 1fr) minmax(88px, 0.6fr) minmax(0, 1fr)",
  env: "minmax(0, 1fr) minmax(0, 1.6fr)",
  volumes: "minmax(0, 1.3fr) minmax(0, 1fr) auto",
  labels: "minmax(0, 1fr) minmax(0, 1.6fr)",
};

type Props<K extends ListKind> = {
  appId: string;
  kind: K;
  settings: AppSettingsDto;
  busy: boolean;
  onSaved: (settings: AppSettingsDto) => void;
};

/** One editable list of the app's settings (ports, variables, folders or labels), saved as a whole. */
export function OverridesSection<K extends ListKind>({ appId, kind, settings, busy, onSaved }: Props<K>) {
  const saved = rowsOf(settings)[kind] as RowsOf[K][];
  const keyed = (list: RowsOf[K][]) => list.map((row) => ({ key: newKey(), row }));
  const [items, setItems] = useState(() => keyed(saved));
  const rows = items.map((i) => i.row);
  const setRows = (list: RowsOf[K][]) => setItems(list.map((row, i) => ({ key: items[i]?.key ?? newKey(), row })));
  const [reveal, setReveal] = useState(false);
  const { sending, state, save } = useSaveSettings(appId);
  const incoming = JSON.stringify(saved);
  const draft = JSON.stringify(rows);
  const changed = draft !== incoming;
  const added = useRef<number | null>(null);
  const customize = (row: RowsOf[K]) => {
    const key = newKey();
    added.current = key;
    setItems([...items, { key, row }]);
  };
  const services = settings.services;
  const [previous, setPrevious] = useState(incoming);
  if (previous !== incoming) {
    setPrevious(incoming);
    if (draft === previous) setItems(keyed(saved));
  }

  const submit = () =>
    void save(listPatch(kind, rows)).then((next) => {
      if (!next) return;
      setItems((current) => current === items ? keyed(rowsOf(next)[kind] as RowsOf[K][]) : current);
      onSaved(next);
    });

  const columns = `${services.length > 1 ? "minmax(0, 0.8fr) " : ""}${COLUMNS[kind]} auto`;

  return (
    <Section inset={false} title={t(`installed.advanced.${kind}`)}>
      <span className={styles.hint}>{t(`installed.advanced.${kind}Hint`)}</span>
      {kind === "ports" && settings.network === "host" && <span className={styles.hint}>{t("installed.networkHint.host")}</span>}
      <ComposeEntries kind={kind} settings={settings} rows={rows} onAdd={customize} />
      <h4>{t("installed.defaults.overrides")}</h4>
      <div className={styles.table} style={{ "--cols": columns } as CSSProperties}>
        {items.length === 0 && <p className={styles.empty}>{t("installed.advanced.none")}</p>}
        {items.map(({ key, row }, i) => {
          const problem = rowError(kind, rows, i);
          return (
            <div key={key} className={styles.item} tabIndex={-1} ref={(node) => {
              if (!node || key !== added.current) return;
              added.current = null;
              node.focus({ preventScroll: true });
              node.scrollIntoView?.({ block: "nearest" });
            }}>
              <div className={styles.row}>
                <RowFields kind={kind} row={row} services={services} reveal={reveal} onChange={(next) => setRows(replaceAt(rows, i, next))} />
                <IconButton className={styles.remove} label={t("installed.advanced.remove")} variant="ghost" onClick={() => setItems(removeAt(items, i))}>
                  <Trash2 aria-hidden="true" />
                </IconButton>
              </div>
              {problem && <span className={styles.error}>{t(problem)}</span>}
            </div>
          );
        })}
      </div>
      <div className={styles.tools}>
        <Button size="sm" icon={<Plus aria-hidden="true" />} disabled={rows.length >= MAX_ROWS || services.length === 0} onClick={() => setRows([...rows, emptyRow(kind, services[0] ?? "")])}>
          {t("installed.advanced.add")}
        </Button>
        {kind === "env" && (
          <span className={styles.toggle}>
            {t("installed.advanced.showValues")}
            <Toggle label={t("installed.advanced.showValues")} checked={reveal} onChange={setReveal} />
          </span>
        )}
      </div>
      <SheetFooter
        cancel={t("common.close")}
        start={
          <>
            {changed && <span>{t("installed.settings.restartNote")}</span>}
            <SaveFeedback state={state} changed={changed} />
          </>
        }
      >
        <Button variant="primary" disabled={!changed || !listValid(kind, rows) || sending || busy} onClick={submit}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
