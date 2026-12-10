import { useId, useState } from "react";
import { jobsApi } from "@/api/appJobs";
import { ApiError } from "@/api/client";
import { Button, Dialog, TextField } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { idFromName, toRequest, validateCustom, type CustomForm } from "./customForm";
import styles from "./Manage.module.css";

type Props = { open: boolean; onOpenChange: (open: boolean) => void; onStarted: (appId: string) => void };

const EMPTY: CustomForm = { id: "", name: "", webPort: "", compose: "" };

/** Installs an app from the user's own Docker Compose file. */
export function CustomAppDialog({ open, onOpenChange, onStarted }: Props) {
  const [form, setForm] = useState(EMPTY);
  const [idTouched, setIdTouched] = useState(false);
  const [tried, setTried] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const composeId = useId();
  const errors = tried ? validateCustom(form) : {};
  const shown = (key: keyof CustomForm) => (errors[key] ? t(errors[key]) : undefined);
  const set = (key: keyof CustomForm, value: string) =>
    setForm((old) => ({ ...old, [key]: value, ...(key === "name" && !idTouched ? { id: idFromName(value) } : {}) }));

  const close = (next: boolean) => {
    if (!next) {
      setForm(EMPTY);
      setIdTouched(false);
      setTried(false);
      setError(null);
    }
    onOpenChange(next);
  };
  const install = () => {
    setTried(true);
    if (Object.keys(validateCustom(form)).length > 0) return;
    setSending(true);
    setError(null);
    jobsApi.custom(toRequest(form)).then(
      (ticket) => (noteStarted(queuedJob(ticket, "install")), setSending(false), onStarted(ticket.appId), close(false)),
      (e: unknown) => (setSending(false), setError(e instanceof ApiError && e.status < 500 ? e.message : t("installed.actionFailed"))),
    );
  };

  return (
    <Dialog
      open={open}
      onOpenChange={close}
      title={t("installed.custom.title")}
      description={t("installed.custom.description")}
      actions={
        <>
          <Button variant="plain" onClick={() => close(false)}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" disabled={sending} onClick={install}>
            {t("installed.custom.install")}
          </Button>
        </>
      }
    >
      <div className={styles.form}>
        <TextField label={t("installed.custom.name")} value={form.name} error={shown("name")} onChange={(e) => set("name", e.currentTarget.value)} />
        <div className={styles.pair}>
          <TextField
            label={t("installed.custom.id")}
            value={form.id}
            error={shown("id")}
            spellCheck={false}
            onChange={(e) => (setIdTouched(true), set("id", e.currentTarget.value))}
          />
          <TextField label={t("installed.custom.webPort")} inputMode="numeric" value={form.webPort} error={shown("webPort")} onChange={(e) => set("webPort", e.currentTarget.value)} />
        </div>
        <label htmlFor={composeId} className={styles.label}>
          {t("installed.custom.compose")}
        </label>
        <textarea
          id={composeId}
          className={styles.compose}
          value={form.compose}
          spellCheck={false}
          placeholder={"services:\n  web:\n    image: nginx:alpine\n    ports:\n      - \"8080:80\""}
          aria-invalid={errors.compose ? true : undefined}
          onChange={(e) => set("compose", e.currentTarget.value)}
        />
        {errors.compose && <p className={styles.error}>{t(errors.compose)}</p>}
        {error && <p className={styles.error}>{error}</p>}
      </div>
    </Dialog>
  );
}
