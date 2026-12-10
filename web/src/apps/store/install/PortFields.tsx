import type { PlannedPortDto } from "@/api/appJobs";
import { TextField } from "@/design";
import { t } from "@/i18n";
import { parsePort, type PortChoices } from "./ports";
import styles from "./Install.module.css";

type Props = { ports: readonly PlannedPortDto[]; choices: PortChoices; onChange: (choices: PortChoices) => void };

/** Published ports; the ones already taken on this server get a field to pick another. */
export function PortFields({ ports, choices, onChange }: Props) {
  return (
    <ul className={styles.ports}>
      {ports.map((p) => {
        const key = String(p.port);
        const label = t("apps.store.ports.port", { port: p.port, protocol: p.protocol.toUpperCase() });
        return (
          <li key={`${p.service}-${key}-${p.protocol}`} className={styles.portRow}>
            <span>{label}</span>
            {p.inUse ? (
              <TextField
                label={t("apps.store.ports.newPort", { port: p.port })}
                hideLabel
                inputMode="numeric"
                className={styles.portField}
                defaultValue={choices[key] === undefined ? "" : String(choices[key])}
                error={choices[key] === undefined ? t("apps.store.ports.inUse") : undefined}
                onChange={(event) => {
                  const chosen = parsePort(event.currentTarget.value);
                  const next = { ...choices };
                  if (chosen === null) delete next[key];
                  else next[key] = chosen;
                  onChange(next);
                }}
              />
            ) : (
              <span className={styles.free}>{t("apps.store.ports.free")}</span>
            )}
          </li>
        );
      })}
    </ul>
  );
}
