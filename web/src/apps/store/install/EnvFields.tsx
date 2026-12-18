import { useId } from "react";
import type { PlannedEnvDto } from "@/api/appJobs";
import { TextField } from "@/design";
import { locale, t } from "@/i18n";
import { isStillMissing, splitRows, type EnvChoices } from "./env";
import { pickText } from "./notes";
import styles from "./Env.module.css";

type Props = { required?: boolean; rows: readonly PlannedEnvDto[]; choices: EnvChoices; onChange: (choices: EnvChoices) => void };

/**
 * The app's environment variables with the catalog's values. The ones that are empty (and the secrets LarOS
 * generates) come first and stay in view; the rest fold under a disclosure.
 */
export function EnvFields({ required = false, rows, choices, onChange }: Props) {
  const { needed, others } = splitRows(rows);
  const field = (i: number) => {
    const row = rows[i];
    if (!row) return null;
    const set = (value: string) => onChange({ ...choices, [String(i)]: value });
    return <EnvRow required={required && row.need === "missing"} key={i} row={row} value={choices[String(i)] ?? row.value} onChange={set} />;
  };
  return (
    <div className={styles.env}>
      {needed.length > 0 && <ul className={styles.list}>{needed.map(field)}</ul>}
      {others.length > 0 && (
        <details className={styles.more}>
          <summary>{t("apps.store.env.more", { count: others.length })}</summary>
          <ul className={styles.list}>{others.map(field)}</ul>
        </details>
      )}
    </div>
  );
}

type RowProps = { required: boolean; row: PlannedEnvDto; value: string; onChange: (value: string) => void };

function EnvRow({ required, row, value, onChange }: RowProps) {
  const hintId = useId();
  const missing = isStillMissing(row, value);
  const hints = [
    pickText(row.description, locale),
    row.services.length > 1 ? t("apps.store.env.services", { services: row.services.join(", ") }) : "",
    missing ? t(required ? "apps.store.env.required" : "apps.store.env.missing") : "",
    row.need === "generated" && !value ? t("apps.store.env.generated") : "",
  ].filter(Boolean);
  return (
    <li className={missing ? `${styles.row} ${styles.missing}` : styles.row}>
      <TextField
        label={row.name}
        type={/password|passwd|secret|token|api_key|_auth$|_pass$|passphrase|stream_key/i.test(row.name) ? "password" : "text"}
        required={required}
        value={value}
        autoComplete="off"
        spellCheck={false}
        aria-describedby={hints.length > 0 ? hintId : undefined}
        onChange={(event) => onChange(event.currentTarget.value)}
      />
      {hints.length > 0 && (
        <p id={hintId} className={styles.hint}>
          {hints.join(" ")}
        </p>
      )}
    </li>
  );
}
