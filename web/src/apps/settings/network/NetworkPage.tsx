import { CircleAlert, Unplug } from "@/design/icons";
import { useCallback, useState } from "react";
import type { WifiNetworkDto } from "@/api/generated/WifiNetworkDto";
import { networkApi } from "@/api/network";
import { Button, Card, EmptyState, LoadingView } from "@/design";
import { t } from "@/i18n";
import pageStyles from "../Settings.module.css";
import { ChangeBanner } from "./ChangeBanner";
import { ConnectionsGroup } from "./ConnectionsGroup";
import { ForgetDialog } from "./ForgetDialog";
import { JoinDialog, type JoinRequest } from "./JoinDialog";
import styles from "./Network.module.css";
import { PrimaryGroup } from "./PrimaryGroup";
import { WifiGroup } from "./WifiGroup";
import { useNetwork } from "./useNetwork";
import { useNetworkChange } from "./useNetworkChange";

/** `undefined` = closed, `null` = hidden network, otherwise the network picked from the list. */
type Joining = WifiNetworkDto | null | undefined;

/**
 * Network settings: adapters, the primary link and Wi-Fi. Every change runs through
 * `useNetworkChange`, which confirms it automatically or lets it roll back.
 */
export function NetworkPage() {
  const { data, refresh, scan, scanning } = useNetwork();
  const onSettled = useCallback(() => void refresh(), [refresh]);
  const change = useNetworkChange(onSettled);
  const [joining, setJoining] = useState<Joining>(undefined);
  const [forgetting, setForgetting] = useState<WifiNetworkDto | null>(null);

  if (data.kind === "loading") return <LoadingView label={t("common.loading")} />;
  if (data.kind === "unavailable") {
    return <EmptyState icon={Unplug} title={t("settings.network.unavailable")} description={t("settings.network.unavailableHint")} />;
  }
  if (data.kind === "error") {
    return (
      <EmptyState icon={CircleAlert} title={t("common.loadFailed")}
        actions={<Button onClick={() => void refresh()}>{t("common.retry")}</Button>} />
    );
  }

  const { status, networks } = data;
  const join = ({ ssid, password, hidden }: JoinRequest) => {
    setJoining(undefined);
    void change.run(() => networkApi.connect(ssid, password, hidden || undefined));
  };
  const forget = (network: WifiNetworkDto) => {
    setForgetting(null);
    void change.run(async () => (await networkApi.forget(network.ssid)).pending);
  };
  const foreignPending = status.pending && change.state.phase === "idle";

  return (
    <div className={pageStyles.page}>
      <ChangeBanner state={change.state} onAbandon={change.abandon} onDismiss={change.dismiss} />
      {foreignPending && (
        <Card padding="md" role="status">
          <p className={styles.note}>{t("settings.network.pendingElsewhere", { seconds: status.pending?.expiresInSeconds ?? 0 })}</p>
        </Card>
      )}
      <ConnectionsGroup interfaces={status.interfaces} />
      <PrimaryGroup status={status} disabled={change.busy} onChoose={(iface) => void change.run(() => networkApi.setPrimary(iface))} />
      <WifiGroup
        status={status}
        networks={networks}
        busy={change.busy}
        scanning={scanning}
        onScan={() => void scan()}
        onToggle={(enabled) => void change.run(() => networkApi.setWifiEnabled(enabled))}
        onJoin={setJoining}
        onDisconnect={() => void change.run(networkApi.disconnect)}
        onForget={setForgetting}
      />
      {forgetting && <ForgetDialog network={forgetting} onCancel={() => setForgetting(null)} onForget={forget} />}
      {joining !== undefined && <JoinDialog network={joining} onCancel={() => setJoining(undefined)} onJoin={join} />}
    </div>
  );
}
