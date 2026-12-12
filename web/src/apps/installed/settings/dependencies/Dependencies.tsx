import { useState } from "react";
import { dependencyApi, type AppDependencyDto } from "@/api/appDependencies";
import { apiErrorText } from "@/api/errorKey";
import { Button, Section, SheetFooter, Spinner } from "@/design";
import { t } from "@/i18n";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useAsync } from "@/lib/useAsync";
import { DependencyCard } from "./DependencyCard";
import { DependencyPicker } from "./DependencyPicker";
import styles from "./Dependencies.module.css";

type Props = { appId: string; busy: boolean };

export function Dependencies(props: Props) {
  const state = useAsync(props.appId, () => dependencyApi.get(props.appId));
  if (state.failed) return (
    <div role="alert">
      {t("common.loadFailed")} <Button onClick={state.reload}>{t("common.retry")}</Button>
    </div>
  );
  if (!state.data) return <Spinner label={t("common.loading")} />;
  return <Editor key={props.appId} {...props} initial={state.data.links} />;
}

function Editor({ appId, busy, initial }: Props & { initial: AppDependencyDto[] }) {
  const [links, setLinks] = useState(initial);
  const [last, setLast] = useState(initial);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState("");
  const overview = useAppsOverview();
  const installed = overview.data?.apps ?? [];
  const disabled = busy || sending || !overview.data || overview.failed;
  const edit = (next: AppDependencyDto[]) => {
    setError("");
    setLinks(next);
  };
  const save = async () => {
    const next = links.map((link) => installed.some((app) => app.id === link.id) ? link : { ...link, approved: false });
    setSending(true);
    try {
      await dependencyApi.save(appId, next);
      edit(next);
      setLast(next);
    } catch (reason) {
      setError(apiErrorText(reason, {}, "installed.dependencies.failed"));
    } finally {
      setSending(false);
    }
  };
  return (
    <Section title={t("installed.advanced.dependencies")} inset={false}>
      <p className={styles.hint}>{t("installed.dependencies.hint")}</p>
      {overview.failed && <p role="alert">{t("common.loadFailed")}</p>}
      {links.map((link) => (
        <DependencyCard
          key={link.id} app={installed.find((app) => app.id === link.id)} link={link} disabled={disabled}
          onChange={(next) => edit(links.map((item) => item.id === link.id ? next : item))}
          onRemove={() => edit(links.filter((item) => item.id !== link.id))}
        />
      ))}
      <DependencyPicker
        installed={installed}
        exclude={new Set([appId, ...links.map((item) => item.id)])}
        disabled={disabled || links.length >= 16}
        onAdd={(id) => edit([...links, { id, required: false, approved: false }])}
      />
      <SheetFooter
        cancel={t("common.close")}
        start={error ? <span role="alert">{error}</span> : last !== initial && links === last && <span role="status">{t("installed.dependencies.saved")}</span>}
      >
        <Button variant="primary" disabled={disabled || links === last} onClick={() => void save()}>
          {t("common.save")}
        </Button>
      </SheetFooter>
    </Section>
  );
}
