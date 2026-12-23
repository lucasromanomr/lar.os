import { useState } from "react";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { Button, Dialog, ListGroup, ListRow, Select, Spinner, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useAction } from "../../useAction";
import type { Resource } from "../../useResource";
import styles from "../Remote.module.css";
import type { ReadResult } from "./addressResource";
import { ExposureNotice } from "./ExposureNotice";

type Props = {
  state: Resource<ReadResult<AppAddressesDto> | null>;
  ready: boolean;
  onSetup: () => void;
  onChanged: () => void;
};

/** Switch and current addresses below the Cloudflare public names. */
export function AppAddressesGroup({ state, ready, onSetup, onChanged }: Props) {
  const [confirm, setConfirm] = useState(false);
  const [chosen, setChosen] = useState("");
  const action = useAction();
  const apps = useAppsOverview().data?.apps;
  const value = state.data?.value;
  const enabled = value?.enabled ?? false;
  const choices = value?.choices ?? [];
  const hasPublication = choices.some((choice) => !choice.handMade);
  const selected = choices.find((choice) => choice.hostname === chosen) ?? choices[0];
  const busy = action.busy !== null;
  const displayError = state.data?.error;
  const description = enabled ? value?.chosen : !ready ? t("appAddresses.needsCredentials")
    : value ? t(hasPublication ? "appAddresses.off" : "appAddresses.noName") : undefined;

  const toggle = () => {
    action.clearError();
    if (!enabled && !hasPublication) onSetup();
    else setConfirm(true);
  };

  const save = async () => {
    const done = await action.run("change", async () => {
      if (enabled) await appAddressesApi.disable();
      else if (selected) await appAddressesApi.enable({ hostname: selected.hostname,
        confirmExposure: true, confirmAdoption: selected.handMade });
    });
    if (done) { setConfirm(false); onChanged(); }
  };

  return <ListGroup anchor="settings.remote.appAddresses" title={t("appAddresses.title")}
    footer={<span className={styles.form}>
      <span>{t("appAddresses.limit")}</span>
      <span>{t("appAddresses.phones")}</span>
      <span>{t("appAddresses.homeAssistant")}</span>
    </span>}>
    <ListRow title={t("appAddresses.switch")}
      subtitle={description ?? undefined}
      trailing={<Toggle checked={enabled} label={t("appAddresses.switch")}
        disabled={busy || (!ready && !enabled) || (ready && !state.data)} onChange={toggle} />} />
    {!state.data && ready && <ListRow title={<Spinner label={t("appAddresses.loading")} />} />}
    {displayError && <ListRow title={<span role="alert" className={styles.error}>{displayError}</span>}
      trailing={<Button size="sm" onClick={() => void state.reload()}>{t("common.retry")}</Button>} />}
    {enabled && value?.addresses.map((item) => (
      <ListRow key={item.appId} title={apps?.find((app) => app.id === item.appId)?.name ?? item.appId}
        subtitle={<a className={styles.link} href={`https://${item.hostname}`} target="_blank" rel="noopener noreferrer">{item.hostname}</a>} />
    ))}
    {confirm && <Dialog open title={t(enabled ? "appAddresses.disable" : "appAddresses.enable")}
      onOpenChange={(open) => !open && !busy && setConfirm(false)}
      actions={<>
        <Button disabled={busy} onClick={() => setConfirm(false)}>{t("common.cancel")}</Button>
        <Button disabled={busy} variant="primary" onClick={() => void save()}>
          {t(busy ? "appAddresses.saving" : enabled ? "appAddresses.disable" : "appAddresses.enable")}
        </Button>
      </>}>
      <div className={styles.form}>
        {enabled ? <p className={styles.note}>{t("appAddresses.disableHint")}</p> : <>
          {choices.length > 1 && selected ? <Select label={t("appAddresses.name")} value={selected.hostname} onChange={setChosen} disabled={busy}
            options={choices.map((choice) => ({ label: choice.hostname, value: choice.hostname }))} /> : <p><bdi>{selected?.hostname}</bdi></p>}
          <ExposureNotice service={selected?.handMade ? selected.service : undefined} />
        </>}
        {action.error && <p className={styles.error} role="alert">{action.error}</p>}
      </div>
    </Dialog>}
  </ListGroup>;
}
