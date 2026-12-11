import type { ApiTokenOptionsDto } from "@/api/generated/ApiTokenOptionsDto";
import { Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Api.module.css";

const OPTIONS: ReadonlyArray<{ field: keyof ApiTokenOptionsDto; label: MessageKey; hint: MessageKey }> = [
  { field: "confirmAll", label: "settings.api.options.confirmAll", hint: "settings.api.options.confirmAll.hint" },
  { field: "simulate", label: "settings.api.options.simulate", hint: "settings.api.options.simulate.hint" },
];

/** The two switches of a token that acts: ask before every change, and simulation. */
export function TokenOptionsFields({ value, disabled, onChange }: {
  value: ApiTokenOptionsDto; disabled?: boolean; onChange: (next: ApiTokenOptionsDto) => void;
}) {
  return (
    <>
      {OPTIONS.map(({ field, label, hint }) => (
        <div key={field} className={styles.option}>
          <span className={styles.optionText}>
            <span>{t(label)}</span>
            <span className={styles.optionHint}>{t(hint)}</span>
          </span>
          <Toggle label={t(label)} checked={value[field]} disabled={disabled}
            onChange={(on) => onChange({ ...value, [field]: on })} />
        </div>
      ))}
    </>
  );
}
