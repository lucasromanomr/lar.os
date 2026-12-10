import { Segmented, TextField, Toggle } from "@/design";
import { t } from "@/i18n";
import { EXPIRIES, MAX_DOWNLOADS, MIN_PASSWORD, type ShareOptions } from "../../lib/shareOptions";
import styles from "./Share.module.css";

export type ShareFormProps = {
  options: ShareOptions;
  onChange: (options: ShareOptions) => void;
  passwordOn: boolean;
  limitOn: boolean;
  onPasswordOn: (on: boolean) => void;
  onLimitOn: (on: boolean) => void;
  /** Error under the field the server or the local check refused. */
  errors: { password?: string; downloads?: string };
};

/** Expiry, optional password and optional download limit for a new link. */
export function ShareForm({ options, onChange, passwordOn, limitOn, onPasswordOn, onLimitOn, errors }: ShareFormProps) {
  const set = (patch: Partial<ShareOptions>) => onChange({ ...options, ...patch });
  return (
    <div className={styles.form}>
      <div className={styles.field}>
        <span className={styles.label}>{t("files.share.expires")}</span>
        <Segmented
          label={t("files.share.expires")}
          value={options.expiry}
          onChange={(expiry) => set({ expiry })}
          options={EXPIRIES.map((value) => ({ value, label: t(`files.share.expiry.${value}`) }))}
        />
      </div>
      <div className={styles.row}>
        <span className={styles.label}>{t("files.share.requirePassword")}</span>
        <Toggle label={t("files.share.requirePassword")} checked={passwordOn} onChange={onPasswordOn} />
      </div>
      {passwordOn && (
        <TextField
          label={t("files.share.password")}
          hideLabel
          type="password"
          autoComplete="new-password"
          placeholder={t("files.share.passwordHint", { n: MIN_PASSWORD })}
          value={options.password}
          onChange={(event) => set({ password: event.currentTarget.value })}
          error={errors.password}
        />
      )}
      <div className={styles.row}>
        <span className={styles.label}>{t("files.share.limitDownloads")}</span>
        <Toggle label={t("files.share.limitDownloads")} checked={limitOn} onChange={onLimitOn} />
      </div>
      {limitOn && (
        <TextField
          label={t("files.share.maxDownloads")}
          hideLabel
          type="number"
          inputMode="numeric"
          min={1}
          max={MAX_DOWNLOADS}
          placeholder={t("files.share.maxDownloads")}
          value={options.maxDownloads}
          onChange={(event) => set({ maxDownloads: event.currentTarget.value })}
          error={errors.downloads}
        />
      )}
    </div>
  );
}
