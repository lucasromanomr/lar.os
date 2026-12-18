import { useState } from "react";
import { jobsApi, type AppComposeDto, type ComposeCheckDto } from "@/api/appJobs";
import { apiErrorText, ruleError } from "@/api/errorKey";
import { PermissionList } from "@/apps/store/install/PermissionList";
import { Badge, Button, Section, SheetFooter, TextArea } from "@/design";
import { t } from "@/i18n";
import { useReloadAfterJob } from "../useReloadAfterJob";
import { useAsync } from "@/lib/useAsync";
import { SaveFeedback } from "../SaveFeedback";
import { failureText, useSaveSettings } from "./useSaveSettings";
import styles from "./Advanced.module.css";

type Props = { appId: string; busy: boolean; /** Changes when a job of the app moves, to reload the file. */ refresh: string };

/** The app's compose file, editable: check it, save it (the app restarts) or go back to the original. */
export function ComposeEditor({ appId, busy, refresh }: Props) {
  const loaded = useAsync(`compose:${appId}`, () => jobsApi.compose(appId));
  const saving = useSaveSettings(appId);
  useReloadAfterJob(refresh, busy, loaded.reload);
  if (!loaded.data) return loaded.failed ? <p role="alert">{t("common.loadFailed")}</p> : <p role="status">{t("common.loading")}</p>;
  return <ComposeForm key={`${loaded.data.edited}:${loaded.data.yaml}`} appId={appId} initial={loaded.data} busy={busy || loaded.loading} saving={saving} />;
}

type FormProps = { appId: string; initial: AppComposeDto; busy: boolean; saving: ReturnType<typeof useSaveSettings> };

function ComposeForm({ appId, initial, busy, saving }: FormProps) {
  const [yaml, setYaml] = useState(initial.yaml);
  const [check, setCheck] = useState<ComposeCheckDto | null>(null);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const sending = checking || saving.sending;
  const validate = async () => {
    setChecking(true);
    setError(null);
    try {
      setCheck(await jobsApi.checkCompose(appId, yaml));
    } catch (e) {
      setError(failureText(e));
    } finally {
      setChecking(false);
    }
  };
  const submit = (file: string | null) => {
    setError(null);
    void saving.saveCompose(file);
  };
  const edit = (text: string) => (setYaml(text), setCheck(null), setError(null));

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
        disabled={sending || busy}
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
              <Button size="sm" disabled={sending || busy} onClick={() => submit(null)}>
                {t("installed.advanced.reset")}
              </Button>
            )}
            {error ? <span className={styles.error} role="alert">{error}</span> : <SaveFeedback state={saving.state} changed={yaml !== initial.yaml} />}
          </>
        }
      >
        <Button disabled={sending || busy} onClick={() => void validate()}>
          {t("installed.advanced.check")}
        </Button>
        <Button variant="primary" disabled={yaml === initial.yaml || sending || busy} onClick={() => submit(yaml)}>
          {t("installed.settings.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
