import { useState } from "react";
import { Button, LinkButton, TextArea, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";

export const CLOUDFLARE_KEYS = "https://dash.cloudflare.com/profile/api-tokens";
const PREFILLED_KEY = CLOUDFLARE_KEYS + "?permissionGroupKeys=" +
  "%5B%7B%22key%22%3A%22dns%22%2C%22type%22%3A%22edit%22%7D%2C" +
  "%7B%22key%22%3A%22zone%22%2C%22type%22%3A%22read%22%7D%2C" +
  "%7B%22key%22%3A%22account_settings%22%2C%22type%22%3A%22read%22%7D%5D&accountId=%2A&zoneId=all&name=LarOS";

/** Key entry and the clipboard fallback each keep their input only in local component state. */
export function CloudflareSignInFields({ kind, busy, submit }: {
  kind: "key" | "paste";
  busy: boolean;
  submit: (value: string) => Promise<boolean>;
}) {
  const [value, setValue] = useState("");
  const key = kind === "key";
  return <form className={styles.form} onSubmit={(event) => {
    event.preventDefault();
    if (busy || !value.trim()) return;
    void submit(value.trim()).then((done) => { if (done && key) setValue(""); });
    if (!key) setValue("");
  }}>
    {key ? <>
      <div><LinkButton href={PREFILLED_KEY} target="_blank" rel="noopener noreferrer">
        {t("cloudflareConnect.createKey")}
      </LinkButton></div>
      <p className={styles.note}>{t("cloudflareConnect.keyPermission")}</p>
      <TextField label={t("cloudflareConnect.key")} type="password" autoComplete="off" spellCheck={false}
        value={value} disabled={busy} onChange={(event) => setValue(event.currentTarget.value)} />
    </> : <>
      <p className={styles.note}>{t("cloudflareConnect.pasteHint")}</p>
      <TextArea rows={3} label={t("cloudflareConnect.paste")} autoComplete="off" spellCheck={false} autoCapitalize="none"
        value={value} disabled={busy} onChange={(event) => setValue(event.currentTarget.value)} />
    </>}
    <div><Button type="submit" variant="primary" disabled={busy || !value.trim()}>
      {t(key ? "cloudflareConnect.continue" : "cloudflareConnect.submitResponse")}
    </Button></div>
  </form>;
}
