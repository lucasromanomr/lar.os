import type { ApiTokenOptionsDto } from "@/api/generated/ApiTokenOptionsDto";
import { Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Api.module.css";

/** The options a token that acts has; every field is always sent. */
export type TokenOptions = Required<ApiTokenOptionsDto>;

/** A token that acts by default: sensitive changes wait for approval, nothing else does. */
export const DEFAULT_OPTIONS: TokenOptions = { simulate: false, confirmAll: false, skipApproval: false };

type Switch = { id: string; label: MessageKey; hint: MessageKey; on: boolean; disabled?: boolean; set: (on: boolean) => TokenOptions };

function switches(value: TokenOptions): Switch[] {
  return [
    // Shown as "ask" so on means safe; asking before every change already covers it.
    { id: "sensitive", label: "settings.api.options.confirmSensitive", hint: "settings.api.options.confirmSensitive.hint",
      on: value.confirmAll || !value.skipApproval, disabled: value.confirmAll, set: (on) => ({ ...value, skipApproval: !on }) },
    { id: "all", label: "settings.api.options.confirmAll", hint: "settings.api.options.confirmAll.hint",
      on: value.confirmAll, set: (on) => ({ ...value, confirmAll: on }) },
    { id: "simulate", label: "settings.api.options.simulate", hint: "settings.api.options.simulate.hint",
      on: value.simulate, set: (on) => ({ ...value, simulate: on }) },
  ];
}

/** The switches of a token that acts: ask before sensitive changes, before every change, and simulation. */
export function TokenOptionsFields({ value, disabled, onChange }: {
  value: TokenOptions; disabled?: boolean; onChange: (next: TokenOptions) => void;
}) {
  return (
    <>
      {switches(value).map((s) => (
        <div key={s.id} className={styles.option}>
          <span className={styles.optionText}>
            <span>{t(s.label)}</span>
            <span className={styles.optionHint}>{t(s.hint)}</span>
          </span>
          <Toggle label={t(s.label)} checked={s.on} disabled={disabled || s.disabled} onChange={(on) => onChange(s.set(on))} />
        </div>
      ))}
    </>
  );
}
