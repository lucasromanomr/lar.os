import { useState } from "react";
import { jobsApi, type RepairPermissionsDto } from "@/api/appJobs";
import { Button, Section } from "@/design";
import { t } from "@/i18n";
import { failureText } from "./useSaveSettings";
import styles from "./Advanced.module.css";

type Props = { appId: string; busy: boolean };

type Outcome = { ok: true; text: string } | { ok: false; text: string };

/** What the person reads after a repair: what changed, or that nothing had to. */
export function repairText(report: RepairPermissionsDto): string {
  if (report.created === 0 && report.fixed === 0) return t("installed.repair.nothing");
  return t("installed.repair.done", { created: report.created, fixed: report.fixed });
}

/**
 * "Repair permissions": gives the app's data folders back to the user its containers run as, for
 * apps that cannot write to folders Docker or an older LarOS created as root.
 */
export function RepairPermissions({ appId, busy }: Props) {
  const [sending, setSending] = useState(false);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const repair = async () => {
    setSending(true);
    setOutcome(null);
    try {
      setOutcome({ ok: true, text: repairText(await jobsApi.repairPermissions(appId)) });
    } catch (e) {
      setOutcome({ ok: false, text: failureText(e) });
    } finally {
      setSending(false);
    }
  };

  return (
    <Section inset={false} title={t("installed.repair.title")}>
      <span className={styles.hint}>{t("installed.repair.hint")}</span>
      <div>
        <Button disabled={busy || sending} onClick={() => void repair()}>
          {t("installed.repair.button")}
        </Button>
      </div>
      {outcome?.ok === true && (
        <span className={styles.hint} role="status">
          {outcome.text}
        </span>
      )}
      {outcome?.ok === false && (
        <span className={styles.error} role="alert">
          {outcome.text}
        </span>
      )}
    </Section>
  );
}
