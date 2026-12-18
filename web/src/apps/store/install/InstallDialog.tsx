import { ShieldAlert, TriangleAlert } from "@/design/icons";
import { useState } from "react";
import { jobsApi, type InstallPreviewDto } from "@/api/appJobs";
import type { InstallLibraryDto } from "@/api/generated/InstallLibraryDto";
import { apiErrorText } from "@/api/errorKey";
import { Button, Sheet, SheetFooter, Skeleton, useMediaQuery } from "@/design";
import { t } from "@/i18n";
import { noteStarted } from "@/lib/appJobs/appEvents";
import { queuedJob } from "@/lib/appJobs/queued";
import { useAsync } from "@/lib/useAsync";
import { AppNotes } from "./AppNotes";
import { InstallResources } from "./InstallResources";
import { changedEnv, isStillMissing, suggestedEnv, type EnvChoices } from "./env";
import { EnvFields } from "./EnvFields";
import { LibraryField } from "./LibraryField";
import { PermissionConsent } from "./PermissionConsent";
import { PermissionList } from "./PermissionList";
import { PortFields } from "./PortFields";
import { changedChoices, choicesProblem, initialChoices, type PortChoices } from "./ports";
import styles from "./Install.module.css";

type Props = {
  storeId: string;
  name: string;
  /** The store's icon, shown with the app while it installs. */
  icon?: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Open the log only for a foreground installation. */
  onStarted?: (jobId: number) => void;
};

/** Shows what installing an app means (permissions, ports) and starts the install. */
export function InstallDialog({ storeId, name, icon, open, onOpenChange, onStarted }: Props) {
  const plan = useAsync(open ? `plan:${storeId}` : "closed", () => (open ? jobsApi.plan(storeId) : Promise.resolve(undefined)));
  if (open && plan.data) return <PlanDialog key={storeId} plan={plan.data} name={name} icon={icon} onOpenChange={onOpenChange} onStarted={onStarted} />;
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t("apps.store.install.title", { name })} description={t("apps.store.install.description")} closeLabel={t("common.close")}>
      {plan.failed ? <p className={styles.problem}>{t("common.loadFailed")}</p> : <PlanSkeleton />}
      <SheetFooter cancel={t("common.cancel")} />
    </Sheet>
  );
}

/** Grey lines where the plan will be, so the sheet keeps its size when it arrives. */
function PlanSkeleton() {
  return (
    <div className={styles.skeleton} role="status" aria-label={t("common.loading")}>
      {[70, 90, 55, 80].map((width) => (
        <Skeleton key={width} width={`${width}%`} height={14} />
      ))}
    </div>
  );
}

type PlanProps = Pick<Props, "name" | "icon" | "onOpenChange" | "onStarted"> & { plan: InstallPreviewDto };

function PlanDialog({ plan, name, icon, onOpenChange, onStarted }: PlanProps) {
  const [choices, setChoices] = useState<PortChoices>(() => initialChoices(plan.ports));
  const [edits, setEdits] = useState<EnvChoices>({});
  const port = plan.webPort && (choices[String(plan.webPort)] ?? plan.webPort);
  const env = { ...suggestedEnv(plan.env, plan.appId, port, window.location), ...edits };
  const setEnv = (next: EnvChoices) => {
    const changes = Object.entries(next).filter(([key, value]) => value !== env[key]);
    setEdits((old) => ({ ...old, ...Object.fromEntries(changes) }));
  };
  const [error, setError] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [library, setLibrary] = useState<InstallLibraryDto>();
  const [allowed, setAllowed] = useState(false);
  const problem = choicesProblem(plan.ports, choices);
  // Host-level power is installed only with the user's approval of exactly these permissions.
  const elevated = plan.permissions.elevated;

  const phone = useMediaQuery("(max-width: 640px)");
  const bundled = plan.appId.startsWith("laros--");
  const needsInput = bundled && plan.env.some((row, i) => isStillMissing(row, env[String(i)]));
  const blocked = needsInput || !plan.supported || plan.installed || problem !== null || sending || (elevated && !allowed);
  const install = (background: boolean) => {
    setSending(true);
    setError(null);
    const approval = elevated ? { approved: plan.permissions } : {};
    const request = {
      storeId: plan.appId, ports: changedChoices(plan.ports, choices), env: changedEnv(plan.env, env), ...approval,
      ...(library && plan.libraryService === library.service && { library }),
    };
    jobsApi.install(request).then(
      (ticket) => {
        noteStarted(queuedJob(ticket, "install", { name, icon }));
        onOpenChange(false);
        if (!background) onStarted?.(ticket.jobId);
      },
      (e: unknown) => (setSending(false), setError(apiErrorText(e, { conflict: "apps.store.install.conflict" }, "apps.store.install.failed"))),
    );
  };

  return (
    <Sheet open onOpenChange={onOpenChange} title={t("apps.store.install.title", { name })} description={t("apps.store.install.description")} closeLabel={t("common.close")}>
      <div className={`${styles.body} enter`}>
        {plan.installed && <p className={styles.warning}>{t("apps.store.installed")}</p>}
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
        <InstallResources id={plan.appId} />
        {plan.notes && <AppNotes notes={plan.notes} />}
        <div className={styles.columns}>
          <section>
            <h3 className={styles.heading}>{t("apps.store.perm.title")}</h3>
            <PermissionList permissions={plan.permissions} />
            {elevated && <PermissionConsent checked={allowed} onChange={setAllowed} />}
          </section>
          {plan.ports.length > 0 && (
            <section>
              <h3 className={styles.heading}>{t("apps.store.ports.title")}</h3>
              <PortFields ports={plan.ports} choices={choices} onChange={setChoices} />
            </section>
          )}
        </div>
        {plan.libraryService && plan.supported && !plan.installed && (
          <LibraryField service={plan.libraryService} selected={library} onChange={setLibrary} />
        )}
        {plan.env.length > 0 && (
          <section className={styles.envSection}>
            <h3 className={styles.heading}>{t("apps.store.env.title")}</h3>
            <p className={styles.detail}>{t("apps.store.env.hint")}</p>
            <EnvFields required={bundled} rows={plan.env} choices={env} onChange={setEnv} />
          </section>
        )}
      </div>
      <SheetFooter
        cancel={phone ? undefined : t("common.cancel")}
        start={(problem || error) && <span className={styles.problemText} role="alert">{error ?? (problem && t(problem))}</span>}
      >
        <Button variant="secondary" size={phone ? "sm" : "md"} disabled={blocked} onClick={() => install(true)}>
          {t("apps.store.install.background")}
        </Button>
        <Button variant="primary" disabled={blocked} onClick={() => install(false)}>
          {t("apps.store.install.confirm")}
        </Button>
      </SheetFooter>
    </Sheet>
  );
}
