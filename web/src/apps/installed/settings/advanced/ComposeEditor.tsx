import { useState } from "react";
import { jobsApi, type AppComposeDto, type ComposeCheckDto } from "@/api/appJobs";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { PermissionList } from "@/apps/store/install/PermissionList";
import { Badge, Button, Section, SheetFooter, TextArea } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { failureText, noteJob } from "./useSaveSettings";
import styles from "./Advanced.module.css";

type Props = { appId: string; busy: boolean; /** Changes when a job of the app moves, to reload the file. */ refresh: string };

/** The app's compose file, editable: check it, save it (the app restarts) or go back to the original. */
export function ComposeEditor({ appId, busy, refresh }: Props) {
  const loaded = useAsync(`compose:${appId}:${refresh}`, () => jobsApi.compose(appId));
  return loaded.data ? <ComposeForm key={`${loaded.data.edited}:${loaded.data.yaml}`} appId={appId} initial={loaded.data} busy={busy} /> : null;
}

type FormProps = { appId: string; initial: AppComposeDto; busy: boolean };

function ComposeForm({ appId, initial, busy }: FormProps) {
  const [yaml, setYaml] = useState(initial.yaml);
  const [check, setCheck] = useState<ComposeCheckDto | null>(null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = <T,>(call: () => Promise<T>, done: (answer: T) => void) => {
    setSending(true);
    setError(null);
    call().then(
      (answer) => (setSending(false), done(answer)),
      (e: unknown) => (setSending(false), setError(failureText(e))),
    );
  };
  const edit = (text: string) => (setYaml(text), setCheck(null));

  return (
    <Section inset={false} title={t("installed.advanced.compose")} action={initial.edited ? <Badge tone="warning">{t("installed.advanced.edited")}</Badge> : undefined}>
      <span className={styles.hint}>{t("installed.advanced.composeHint")}</span>
      <TextArea
        className={styles.compose}
        label={t("installed.advanced.compose")}
        hideLabel
        code
        rows={20}
        wrap="off"
        value={yaml}
        spellCheck={false}
        autoCapitalize="off"
        autoCorrect="off"
        onChange={(e) => edit(e.currentTarget.value)}
      />
      {check && check.errors.length > 0 && (
        <ul className={styles.errors} role="alert">
          {check.errors.map((p) => (
            <li key={p.error}>{apiErrorText(ruleError(p.code, p.params, p.error), {}, "installed.advanced.checkFailed")}</li>
          ))}
        </ul>
      )}
      {check && check.errors.length === 0 && (
        <>
          <span className={styles.hint}>{t("installed.advanced.checkOk")}</span>
          <PermissionList permissions={check.permissions} />
        </>
      )}
      <SheetFooter
        cancel={t("common.close")}
        start={
          <>
            {initial.edited && (
              <Button size="sm" disabled={sending || busy} onClick={() => run(() => jobsApi.resetCompose(appId), noteJob)}>
                {t("installed.advanced.reset")}
              </Button>
            )}
            {error && <span className={styles.error} role="alert">{error}</span>}
          </>
        }
      >
        <Button disabled={sending} onClick={() => run(() => jobsApi.checkCompose(appId, yaml), setCheck)}>
          {t("installed.advanced.check")}
        </Button>
        <Button variant="primary" disabled={yaml === initial.yaml || sending || busy} onClick={() => run(() => jobsApi.saveCompose(appId, yaml), noteJob)}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
