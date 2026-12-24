import { useState } from "react";
import { ApiError } from "@/api/client";
import type { CloudflareCredentialDto } from "@/api/generated/CloudflareCredentialDto";
import type { AppAddressSetupDto } from "@/api/generated/AppAddressSetupDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { Button, Dialog, Select, Spinner, TextField } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../../useAction";
import { useResource } from "../../useResource";
import styles from "../Remote.module.css";
import { normalizeHostname } from "../status";
import { readAddresses } from "./addressResource";
import { AutoAddressChoice } from "./AutoAddressChoice";
import { ExposureNotice } from "./ExposureNotice";
import { AddressHostname } from "./AddressHostname";
import { addressConnectionErrorKey, addressErrorKey } from "./addressErrors";
import { useAddressPreview } from "./useAddressPreview";

type Callbacks = { onDone: () => void; onNotNow: () => void; credential?: CloudflareCredentialDto };
const loadSetup = () => readAddresses(appAddressesApi.setup);

/** Guided setup that can be mounted once Cloudflare is connected. */
export function SetupAppAddresses(callbacks: Callbacks) {
  const data = useResource(loadSetup);
  if (data.data?.value) return <SetupForm data={data.data.value} {...callbacks} />;
  const key = addressConnectionErrorKey(data.data?.code, callbacks.credential);
  const error = key ? t(key) : data.data?.error;
  return <Dialog open focusTitle title={t("appAddresses.setup")} onOpenChange={(open) => !open && callbacks.onNotNow()}
    actions={<>
      <Button onClick={callbacks.onNotNow}>{t("appAddresses.notNow")}</Button>
      {error && <Button onClick={() => void data.reload()}>{t("common.retry")}</Button>}
    </>}>
    {error ? <p className={styles.error} role="alert">{error}</p> : <Spinner label={t("appAddresses.loading")} />}
  </Dialog>;
}

function SetupForm({ data, onDone, onNotNow, credential = "none" }: Callbacks & { data: AppAddressSetupDto }) {
  const initial = data.zones.length === 1 ? data.zones[0] : null;
  const [autoNewApps, setAutoNewApps] = useState(true);
  const [zone, setZone] = useState(initial?.zone ?? "");
  const [typed, setTyped] = useState(initial?.proposal?.hostname ?? "");
  const [resolved, setResolved] = useState<{ name: string; service: string | null }>();
  const action = useAction((error) => addressErrorKey(error, credential));
  const choice = data.zones.find((item) => item.zone === zone);
  const name = normalizeHostname(typed);
  const contains = (candidate: string) => Boolean(name && (name === candidate || name.endsWith(`.${candidate}`)));
  const matchingZone = data.zones.reduce((best, item) => contains(item.zone) && item.zone.length > best.length ? item.zone : best, "");
  const inZone = matchingZone === zone;
  const proposal = choice?.proposal?.hostname === name ? choice.proposal : null;
  const service = resolved && resolved.name === name ? resolved.service : proposal?.kind === "handMade" ? proposal.service : undefined;
  const ready = !data.missingTunnel && !data.missingToken;
  const preview = useAddressPreview(name, ready && choice?.supported && inZone ? zone : null);
  const previewKey = addressConnectionErrorKey(preview?.code, credential);
  const busy = action.busy !== null;

  const select = (next: string) => {
    setZone(next);
    setTyped(data.zones.find((item) => item.zone === next)?.proposal?.hostname ?? "");
    setResolved(undefined);
    action.clearError();
  };

  const submit = async () => {
    if (!name || !choice?.supported || !inZone || !ready || busy) return;
    const done = await action.run("enable", async () => {
      try {
        await appAddressesApi.enable({ hostname: name, confirmExposure: true, confirmAdoption: service !== undefined,
          createName: !proposal || proposal.kind === "new", autoNewApps });
      } catch (error) {
        if (error instanceof ApiError && error.code === "app_addresses_adoption_confirmation_required") {
          const settings = await readAddresses(appAddressesApi.read);
          const manual = settings.value?.choices.find((item) => item.handMade && item.hostname === name);
          if (manual) setResolved({ name, service: manual.service });
        }
        throw error;
      }
    });
    if (done) onDone();
  };

  return <Dialog open focusTitle title={t("appAddresses.setup")} onOpenChange={(open) => !open && !busy && onNotNow()}
    actions={<>
      <Button disabled={busy} onClick={onNotNow}>{t("appAddresses.notNow")}</Button>
      <Button variant="primary" type="submit" form="app-address-setup" disabled={!ready || !choice?.supported || !name || !inZone || busy}>
        {t(busy ? "appAddresses.saving" : "appAddresses.enable")}
      </Button>
    </>}>
    <form className={styles.form} id="app-address-setup" onSubmit={(event) => { event.preventDefault(); void submit(); }}>
      {!ready && <p className={styles.note}>{t("appAddresses.needsCredentials")}</p>}
      {ready && data.zones.length === 0 && <p className={styles.note}>{t("appAddresses.noZones")}</p>}
      {data.zones.length > 1 && <Select label={t("appAddresses.zone")} value={zone} onChange={select} disabled={busy}
        options={[{ value: "", label: t("appAddresses.chooseZone") }, ...data.zones.map((item) => ({ value: item.zone, label: item.zone }))]} />}
      {data.zones.length === 1 && <p className={styles.note}>{t("appAddresses.selectedZone")} <AddressHostname hostname={zone} /></p>}
      {choice && !choice.supported && <p role="status" className={styles.note}>{t("appAddresses.unsupported")}</p>}
      {choice?.supported && <>
        <TextField autoComplete="off" autoCapitalize="none" spellCheck={false} label={t("appAddresses.name")}
          value={typed} disabled={busy} error={typed && !name ? t("settings.remote.domain.invalid") : name && !inZone ? t("appAddresses.zoneMismatch") : undefined}
          onChange={(event) => { setTyped(event.currentTarget.value); action.clearError(); }} />
        <AutoAddressChoice checked={autoNewApps} disabled={busy} onChange={setAutoNewApps} />
        <div aria-live="polite" className={styles.note}>
          {name && inZone && !preview && <Spinner label={t("appAddresses.previewLoading")} />}
          {preview?.error && <p role="alert" className={styles.error}>{previewKey ? t(previewKey) : preview.error}</p>}
          {preview?.value && <><p>{t(autoNewApps ? "appAddresses.preview" : "appAddresses.previewExamples")}</p>
            <ul>{preview.value.map((example) => <li key={example.appId}><AddressHostname hostname={example.hostname} /></li>)}</ul></>}
        </div>
        <ExposureNotice service={service} />
      </>}
      {action.error && <p className={styles.error} role="alert">{action.error}</p>}
    </form>
  </Dialog>;
}
