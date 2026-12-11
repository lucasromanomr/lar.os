import { type FormEvent, useState } from "react";
import type { WireguardSettingsRequest } from "@/api/generated/WireguardSettingsRequest";
import { Button, Dialog, Segmented, TextField } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";
import { parsePort } from "./device";

type Props = {
  initial: WireguardSettingsRequest;
  /** Home networks devices reach in "home network" mode, shown as a hint. */
  lan: string[];
  /** Whether devices exist: the network can then no longer change. */
  hasDevices: boolean;
  onCancel: () => void;
  /** Saves; answers the translated failure, or `null`. */
  onSave: (body: WireguardSettingsRequest) => Promise<string | null>;
};

type Route = "home" | "all";

/** The VPN server's settings: address people dial, UDP port, tunnel network, routing and DNS. */
export function ServerDialog({ initial, lan, hasDevices, onCancel, onSave }: Props) {
  const [endpoint, setEndpoint] = useState(initial.endpoint);
  const [port, setPort] = useState(String(initial.port));
  const [subnet, setSubnet] = useState(initial.subnet);
  const [route, setRoute] = useState<Route>(initial.routeAll ? "all" : "home");
  const [dns, setDns] = useState(initial.dns);
  const [invalid, setInvalid] = useState<"endpoint" | "port" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const number = parsePort(port);
    const problem = !endpoint.trim() ? "endpoint" : number === null ? "port" : null;
    setInvalid(problem);
    if (problem || number === null) return;
    setSaving(true);
    setError(await onSave({ ...initial, endpoint: endpoint.trim(), port: number, subnet: subnet.trim(), routeAll: route === "all", dns: dns.trim() }));
    setSaving(false);
  };

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()} title={t("settings.remote.wireguard.setup")}
      actions={
        <>
          <Button onClick={onCancel}>{t("common.cancel")}</Button>
          <Button variant="primary" type="submit" form="lar-wireguard-form" disabled={saving}>{t("common.save")}</Button>
        </>
      }>
      <form id="lar-wireguard-form" className={styles.form} onSubmit={(e) => void submit(e)} noValidate>
        <TextField label={t("settings.remote.wireguard.endpoint")} value={endpoint} autoFocus autoComplete="off"
          autoCapitalize="none" spellCheck={false} placeholder="home.example.com"
          error={invalid === "endpoint" ? t("settings.remote.wireguard.endpointMissing") : undefined}
          onChange={(e) => setEndpoint(e.currentTarget.value)} />
        <p className={styles.note}>{t("settings.remote.wireguard.endpointHint")}</p>
        <TextField label={t("settings.remote.wireguard.port")} value={port} inputMode="numeric"
          error={invalid === "port" ? t("settings.remote.wireguard.portRange") : undefined}
          onChange={(e) => setPort(e.currentTarget.value)} />
        <TextField label={t("settings.remote.wireguard.subnet")} value={subnet} disabled={hasDevices}
          autoComplete="off" spellCheck={false} onChange={(e) => setSubnet(e.currentTarget.value)} />
        {hasDevices && <p className={styles.note}>{t("settings.remote.wireguard.subnetLocked")}</p>}
        <Segmented label={t("settings.remote.wireguard.route")} value={route} onChange={setRoute}
          options={[
            { value: "home", label: t("settings.remote.wireguard.routeHome") },
            { value: "all", label: t("settings.remote.wireguard.routeAll") },
          ]} />
        <p className={styles.note}>
          {route === "all" ? t("settings.remote.wireguard.routeAllHint") : t("settings.remote.wireguard.routeHomeHint", { networks: lan.join(", ") || "—" })}
        </p>
        <TextField label={t("settings.remote.wireguard.dns")} value={dns} autoComplete="off" spellCheck={false}
          placeholder="1.1.1.1" onChange={(e) => setDns(e.currentTarget.value)} />
        {error && <p className={styles.error} role="alert">{error}</p>}
      </form>
    </Dialog>
  );
}
