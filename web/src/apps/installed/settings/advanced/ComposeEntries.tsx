import type { AppSettingsDto } from "@/api/appJobs";
import { Badge, Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { composeEntries } from "./fileRows";
import { MAX_ROWS, type ListKind, type RowsOf } from "./rows";
import styles from "./Advanced.module.css";

type Props<K extends ListKind> = {
  kind: K;
  settings: AppSettingsDto;
  rows: RowsOf[K][];
  onAdd: (row: RowsOf[K]) => void;
};

/** File entries stay separate from editable rows, including when the user removes an override. */
export function ComposeEntries<K extends ListKind>({ kind, settings, rows, onAdd }: Props<K>) {
  const entries = composeEntries(settings, kind, rows);
  if (!entries.length) return null;
  return (
    <ListGroup title={t(kind === "ports" ? "installed.defaults.composePorts" : "installed.defaults.fromCompose")} footer={t(kind === "volumes" ? "installed.defaults.foldersHint" : "installed.defaults.inherit")}>
      {entries.map(({ service, title, row, overridden }) => (
        <ListRow
          key={`${service}:${title}`}
          title={<span className={styles.entry}>{title}</span>}
          subtitle={<span className={styles.entry}>{service}</span>}
          trailing={overridden ? (
            <Badge tone="accent">{t("installed.defaults.custom")}</Badge>
          ) : row ? (
            <Button size="sm" aria-label={t("installed.defaults.changeTarget", { service, title })} disabled={rows.length >= MAX_ROWS} onClick={() => onAdd(row as RowsOf[K])}>
              {t("installed.defaults.change")}
            </Button>
          ) : undefined}
        />
      ))}
    </ListGroup>
  );
}
