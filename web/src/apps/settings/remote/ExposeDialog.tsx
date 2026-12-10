import { type FormEvent, useState } from "react";
import type { CreateExposureRequest } from "@/api/generated/CreateExposureRequest";
import type { ExposureModeDto } from "@/api/generated/ExposureModeDto";
import type { RouteDto } from "@/api/generated/RouteDto";
import { Button, Dialog, Segmented, Select, TextField, Toggle } from "@/design";
import { type MessageKey, t } from "@/i18n";
import styles from "./Remote.module.css";
import { exposurePortError } from "./status";

type Props = {
  routes: readonly RouteDto[];
  onCancel: () => void;
  onSave: (body: CreateExposureRequest) => Promise<MessageKey | null>;
};

/** Serves one app on this device's `ts.net` name: to the tailnet, or with Funnel to everyone. */
export function ExposeDialog({ routes, onCancel, onSave }: Props) {
  const [routeId, setRouteId] = useState(String(routes[0]?.id ?? ""));
  const [mode, setMode] = useState<ExposureModeDto>("tailnet");
  const [port, setPort] = useState("8443");
  const [confirmFunnel, setConfirmFunnel] = useState(false);
  const [portError, setPortError] = useState<MessageKey | null>(null);
  const [error, setError] = useState<MessageKey | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const number = Number(port);
    const problem = exposurePortError(mode, number);
    setPortError(problem);
    if (problem || !routeId) return;
    if (mode === "funnel" && !confirmFunnel) return setError("settings.remote.expose.confirmNeeded");
    setSaving(true);
    setError(await onSave({ routeId: Number(routeId), mode, port: number, confirmFunnel: mode === "funnel" && confirmFunnel }));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.expose.title")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-expose-form" disabled={saving || routes.length === 0}>{t("settings.remote.publish")}</Button>
        </>
      }>
      <form id="lar-expose-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <Select label={t("settings.remote.app")} value={routeId} onChange={setRouteId}
          options={routes.map((r) => ({ value: String(r.id), label: r.appId ?? r.hostname }))} />
        <Segmented label={t("settings.remote.expose.who")} value={mode} onChange={setMode}
          options={[
            { value: "tailnet", label: t("settings.remote.expose.tailnet") },
            { value: "funnel", label: t("settings.remote.expose.funnel") },
          ]} />
        <TextField label={t("settings.remote.expose.port")} value={port} inputMode="numeric"
          onChange={(e) => setPort(e.currentTarget.value)} error={portError ? t(portError) : undefined} />
        <p className={styles.note}>{t(mode === "funnel" ? "settings.remote.expose.funnelHint" : "settings.remote.expose.tailnetHint")}</p>
        {mode === "funnel" && (
          <label className={styles.switchRow}>
            {t("settings.remote.expose.confirm")}
            <Toggle label={t("settings.remote.expose.confirm")} checked={confirmFunnel} onChange={setConfirmFunnel} />
          </label>
        )}
        {error && <p className={styles.error} role="alert">{t(error)}</p>}
      </form>
    </Dialog>
  );
}
