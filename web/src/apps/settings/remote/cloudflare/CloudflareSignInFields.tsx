import { LinkButton, TextArea, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";
import { cloudflareKeyTemplate } from "./cloudflareKeyTemplate";

/** Renders the active key or response form, submitted from the dialog footer. */
export function CloudflareSignInFields({ id, kind, busy, value, onChange, submit }: {
  id: string;
  kind: "key" | "paste";
  busy: boolean;
  value: string;
  onChange: (value: string) => void;
  submit: () => void;
}) {
  return <form id={id} className={styles.form} onSubmit={(event) => {
    event.preventDefault();
    submit();
  }}>
    {kind === "key" ? <>
      <div><LinkButton href={cloudflareKeyTemplate()} target="_blank" rel="noopener noreferrer">
        {t("cloudflareConnect.createKey")}
      </LinkButton></div>
      <p className={styles.note}>{t("cloudflareConnect.keyPermission")}</p>
      <TextField label={t("cloudflareConnect.key")} type="password" autoComplete="off" spellCheck={false}
        value={value} disabled={busy} onChange={(event) => onChange(event.currentTarget.value)} />
    </> : <>
      <p className={styles.note}>{t("cloudflareConnect.pasteHint")}</p>
      <TextArea rows={3} label={t("cloudflareConnect.paste")} autoComplete="off" spellCheck={false} autoCapitalize="none"
        value={value} disabled={busy} onChange={(event) => onChange(event.currentTarget.value)} onKeyDown={(event) => {
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          event.currentTarget.form?.requestSubmit();
        }} />
    </>}
  </form>;
}
