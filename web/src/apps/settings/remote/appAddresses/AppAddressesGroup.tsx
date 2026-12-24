import { useState } from "react";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { Button, Dialog, ListGroup, ListRow, Select, Spinner, Toggle } from "@/design";
import { t } from "@/i18n";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { AddressHostname } from "./AddressHostname";
import { AddressHelp } from "./AddressHelp";
import { AppAddressRow } from "./AppAddressRow";
import { addressSuffix } from "./addressPresentation";
import { useAction } from "../../useAction";
import { addressErrorKey } from "./addressErrors";
import type { Resource } from "../../useResource";
import styles from "../Remote.module.css";
import type { ReadResult } from "./addressResource";
import { AutoAddressChoice } from "./AutoAddressChoice";
import { ExposureNotice } from "./ExposureNotice";

type Props = {
  state: Resource<ReadResult<AppAddressesDto> | null>;
  ready: boolean;
  onSetup: () => void;
  onChanged: () => void;
};

/** Switch and current addresses next to the Cloudflare connection. */
export function AppAddressesGroup({ state, ready, onSetup, onChanged }: Props) {
  const [confirm, setConfirm] = useState(false);
  const [autoAtSetup, setAutoAtSetup] = useState(true);
  const [chosen, setChosen] = useState("");
  const action = useAction(addressErrorKey);
  const paths = new Map(useAppsOverview().data?.apps.map((app) => [app.id, app.webPath]));
  const value = state.data?.value;
  const enabled = value?.enabled ?? false;
  const suffix = value ? addressSuffix(value) : null;
  const choices = value?.choices ?? [];
  const hasPublication = choices.some((choice) => !choice.handMade);
  const selected = choices.find((choice) => choice.hostname === chosen) ?? choices[0];
  const busy = action.busy !== null;
  const displayError = state.data?.error ?? (state.failed ? t("common.loadFailed") : null);
  const description = enabled ? value?.chosen && <AddressHostname hostname={value.chosen} /> : !ready ? t("appAddresses.needsCredentials")
    : value ? t(hasPublication ? "appAddresses.off" : "appAddresses.noName") : undefined;

  const toggle = () => {
    action.clearError();
    if (!enabled && !hasPublication) onSetup();
    else { setAutoAtSetup(true); setConfirm(true); }
  };

  const save = async () => {
    const done = await action.run("change", async () => {
      if (enabled) await appAddressesApi.disable();
      else if (selected) await appAddressesApi.enable({ hostname: selected.hostname,
        confirmExposure: true, confirmAdoption: selected.handMade, autoNewApps: autoAtSetup });
    });
    if (done) { setConfirm(false); onChanged(); }
  };

  const changeDefault = async (next: boolean) => {
    if (await action.run("new-apps", () => appAddressesApi.setAutoNewApps({ enabled: next }))) onChanged();
  };

  return <ListGroup anchor="appAddresses.title" title={t("appAddresses.title")}
    footer={<AddressHelp />}>
    <ListRow multiline title={t("appAddresses.switch")}
      subtitle={description ?? undefined}
      trailing={<Toggle checked={enabled} label={t("appAddresses.switch")}
        disabled={busy || (!ready && !enabled) || (ready && !state.data)} onChange={toggle} />} />
    {value?.enabled && <ListRow multiline title={t("appAddresses.autoNewApps")}
      subtitle={t("appAddresses.autoNewAppsHint")}
      trailing={<Toggle checked={value.autoNewApps} label={t("appAddresses.autoNewApps")}
        disabled={busy || confirm} onChange={(next) => void changeDefault(next)} />} />}
    {!confirm && action.error && <ListRow multiline title={<span role="alert" className={styles.error}>{action.error}</span>} />}
    {!state.data && !state.failed && <ListRow title={<Spinner label={t("appAddresses.loading")} />} />}
    {displayError && <ListRow multiline title={<span role="alert" className={styles.error}>{displayError}</span>}
      trailing={<Button size="sm" onClick={() => void state.reload()}>{t("common.retry")}</Button>} />}
    {value && !value.handMadeKnown && <ListRow multiline title={<span className={styles.note}>{t("appAddresses.rows.handMadeUnknown")}</span>} />}
    {value?.apps.length === 0 && <ListRow multiline title={t("appAddresses.rows.empty")} />}
    {value?.apps.map((row) => <AppAddressRow key={row.appId} row={row} webPath={paths.get(row.appId)} suffix={suffix} manage onChanged={onChanged} />)}
    {confirm && <Dialog open title={t(enabled ? "appAddresses.disable" : "appAddresses.enable")}
      onOpenChange={(open) => !open && !busy && setConfirm(false)}
      actions={<>
        <Button disabled={busy} onClick={() => setConfirm(false)}>{t("common.cancel")}</Button>
        <Button disabled={busy} variant="primary" onClick={() => void save()}>
          {t(busy ? "appAddresses.saving" : enabled ? "appAddresses.disable" : "appAddresses.enable")}
        </Button>
      </>}>
      <div className={styles.form}>
        {enabled ? <>
          <p className={styles.note}>{t("appAddresses.disableHint")}</p>
          {value?.apps.some((row) => row.handMadeHostnames.length > 0) &&
            <p className={styles.note}>{t("appAddresses.rows.handMadeKeepWorking")}</p>}
        </> : <>
          {choices.length > 1 && selected ? <Select label={t("appAddresses.name")} value={selected.hostname} onChange={setChosen} disabled={busy}
            options={choices.map((choice) => ({ label: choice.hostname, value: choice.hostname }))} />
            : selected && <p><AddressHostname hostname={selected.hostname} /></p>}
          <AutoAddressChoice checked={autoAtSetup} disabled={busy} onChange={setAutoAtSetup} />
          <ExposureNotice service={selected?.handMade ? selected.service : undefined} />
        </>}
        {action.error && <p className={styles.error} role="alert">{action.error}</p>}
      </div>
    </Dialog>}
  </ListGroup>;
}
