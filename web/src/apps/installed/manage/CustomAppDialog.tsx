import { useState } from "react";
import { jobsApi, type ConvertedAppDto } from "@/api/appJobs";
import { apiErrorText } from "@/api/errorKey";
import { Button, Sheet, SheetFooter } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { ReviewStep } from "./ReviewStep";
import { SourceStep } from "./SourceStep";
import { toRequest, validateCustom, type CustomForm } from "./customForm";
import { EMPTY_SOURCE, convertRequest, type SourceKind } from "./customSource";
import styles from "./Manage.module.css";

type Props = { open: boolean; onOpenChange: (open: boolean) => void; onStarted: (appId: string) => void };

const FAILURES = {
  invalid: "installed.custom.error.convert",
  unavailable: "installed.custom.error.download",
  conflict: "installed.custom.error.conflict",
} as const;

/** The problem to show for a failed call, in the person's language. */
function failure(e: unknown): string {
  return apiErrorText(e, FAILURES, "installed.actionFailed");
}

/** Installs an app from a Compose file, a link to one, a `docker run` command or a form. */
export function CustomAppDialog({ open, onOpenChange, onStarted }: Props) {
  const [kind, setKind] = useState<SourceKind>("compose");
  const [draft, setDraft] = useState(EMPTY_SOURCE);
  const [converted, setConverted] = useState<ConvertedAppDto | null>(null);
  const [form, setForm] = useState<CustomForm>({ id: "", name: "", webPort: "", compose: "" });
  const [tried, setTried] = useState(false);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [allowed, setAllowed] = useState(false);
  const permissions = converted?.preview.permissions;

  const close = (next: boolean) => {
    if (!next) {
      setDraft(EMPTY_SOURCE);
      setConverted(null);
      setAllowed(false);
      setTried(false);
      setError(null);
    }
    onOpenChange(next);
  };
  const preview = () => {
    const body = convertRequest(kind, draft);
    if (typeof body === "string") return setError(t(body));
    setSending(true);
    setError(null);
    jobsApi.convert(body).then(
      (result) => {
        setSending(false);
        setConverted(result);
        const { appId, name, webPort } = result.preview;
        setForm({ id: appId, name, webPort: webPort === null ? "" : String(webPort), compose: result.compose });
      },
      (e: unknown) => (setSending(false), setError(failure(e))),
    );
  };
  const install = () => {
    setTried(true);
    if (Object.keys(validateCustom(form)).length > 0) return;
    setSending(true);
    setError(null);
    const approval = permissions?.elevated ? { approved: permissions } : {};
    jobsApi.custom({ ...toRequest(form), ...approval }).then(
      (ticket) => (noteStarted(queuedJob(ticket, "install", { name: form.name })), setSending(false), onStarted(ticket.appId), close(false)),
      (e: unknown) => (setSending(false), setError(failure(e))),
    );
  };

  const problem = error && (
    <p className={styles.error} role="alert">
      {error}
    </p>
  );
  const footer = converted ? (
    <SheetFooter start={problem}>
      <Button variant="plain" onClick={() => (setConverted(null), setAllowed(false), setError(null))}>
        {t("installed.custom.back")}
      </Button>
      <Button variant="primary" disabled={sending || (permissions?.elevated === true && !allowed)} onClick={install}>
        {t("installed.custom.install")}
      </Button>
    </SheetFooter>
  ) : (
    <SheetFooter start={problem} cancel={t("common.cancel")}>
      <Button variant="primary" disabled={sending} onClick={preview}>
        {t("installed.custom.review")}
      </Button>
    </SheetFooter>
  );
  return (
    <Sheet open={open} onOpenChange={close} title={t("installed.custom.title")} description={t("installed.custom.description")} closeLabel={t("common.close")} size="lg">
      {converted ? (
        <ReviewStep
          converted={converted}
          form={form}
          errors={tried ? validateCustom(form) : {}}
          onChange={(key, value) => setForm((old) => ({ ...old, [key]: value }))}
          allowed={allowed}
          onAllowed={setAllowed}
        />
      ) : (
        <SourceStep kind={kind} onKind={(next) => (setKind(next), setError(null))} draft={draft} onDraft={setDraft} />
      )}
      {footer}
    </Sheet>
  );
}
