import { ShieldAlert, TriangleAlert } from "@/design/icons";
import { useState } from "react";
import { jobsApi, type InstallPreviewDto } from "@/api/appJobs";
import { ApiError } from "@/api/client";
import { Button, Dialog, Spinner } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { useAsync } from "@/lib/useAsync";
import { PermissionList } from "./PermissionList";
import { PortFields } from "./PortFields";
import { changedChoices, choicesProblem, initialChoices, type PortChoices } from "./ports";
import styles from "./Install.module.css";

type Props = { storeId: string; name: string; open: boolean; onOpenChange: (open: boolean) => void };

/** Shows what installing an app means (permissions, ports) and starts the install. */
export function InstallDialog({ storeId, name, open, onOpenChange }: Props) {
  const plan = useAsync(open ? `plan:${storeId}` : "closed", () => (open ? jobsApi.plan(storeId) : Promise.resolve(undefined)));
  if (open && plan.data) return <PlanDialog key={storeId} plan={plan.data} name={name} onOpenChange={onOpenChange} />;
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("apps.store.install.title", { name })}
      description={t("apps.store.install.description")}
      actions={<CancelButton onOpenChange={onOpenChange} />}
    >
      {plan.failed ? <p className={styles.problem}>{t("common.loadFailed")}</p> : <Spinner label={t("common.loading")} />}
    </Dialog>
  );
}

function CancelButton({ onOpenChange }: { onOpenChange: (open: boolean) => void }) {
  return (
    <Button variant="plain" onClick={() => onOpenChange(false)}>
      {t("common.cancel")}
    </Button>
  );
}

function PlanDialog({ plan, name, onOpenChange }: { plan: InstallPreviewDto; name: string; onOpenChange: (open: boolean) => void }) {
  const [choices, setChoices] = useState<PortChoices>(() => initialChoices(plan.ports));
  const [error, setError] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const problem = choicesProblem(plan.ports, choices);

  const install = () => {
    setSending(true);
    setError(null);
    jobsApi.install({ storeId: plan.appId, ports: changedChoices(plan.ports, choices) }).then(
      (ticket) => (noteStarted(queuedJob(ticket, "install")), onOpenChange(false)),
      (e: unknown) => (setSending(false), setError(e instanceof ApiError && e.status === 409 ? e.message : t("apps.store.install.failed"))),
    );
  };

  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      title={t("apps.store.install.title", { name })}
      description={t("apps.store.install.description")}
      actions={
        <>
          <CancelButton onOpenChange={onOpenChange} />
          <Button variant="primary" disabled={!plan.supported || problem !== null || sending} onClick={install}>
            {t("apps.store.install.confirm")}
          </Button>
        </>
      }
    >
      <div className={styles.body}>
        {!plan.supported && (
          <p className={styles.problem}>
            <TriangleAlert aria-hidden="true" /> {t("apps.store.install.unsupported")}
          </p>
        )}
        {plan.permissions.elevated && (
          <p className={styles.warning}>
            <ShieldAlert aria-hidden="true" /> {t("apps.store.install.elevated")}
          </p>
        )}
        <h3 className={styles.heading}>{t("apps.store.perm.title")}</h3>
        <PermissionList permissions={plan.permissions} />
        {plan.ports.length > 0 && (
          <>
            <h3 className={styles.heading}>{t("apps.store.ports.title")}</h3>
            <PortFields ports={plan.ports} choices={choices} onChange={setChoices} />
          </>
        )}
        {problem && <p className={styles.problem}>{t(problem)}</p>}
        {error && <p className={styles.problem}>{error}</p>}
      </div>
    </Dialog>
  );
}
