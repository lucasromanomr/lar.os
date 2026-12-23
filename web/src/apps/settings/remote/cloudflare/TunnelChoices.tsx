import { useId } from "react";
import type { TunnelCandidateDto } from "@/api/generated/TunnelCandidateDto";
import { Button, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";

/** Explains which existing addresses start working before offering explicit reuse. */
export function TunnelChoices({ tunnels, busy, createHintId, onUse }: {
  tunnels: TunnelCandidateDto[];
  busy: boolean;
  createHintId: string;
  onUse: (id: string) => void;
}) {
  const details = useId();
  return <>
    <ListGroup>
      {tunnels.map((tunnel, index) => (
        <ListRow key={tunnel.id} title={<bdi>{tunnel.name}</bdi>}
          subtitle={<span id={`${details}-${index}`} className={styles.form}>
            {tunnel.hostnames.length > 0 && <bdi>{tunnel.hostnames.join(", ")}</bdi>}
            {tunnel.connectorRunning && <span>{t("cloudflareConnect.connectorElsewhere")}</span>}
            {tunnel.managedLocally && <span>{t("cloudflareConnect.localConfig")}</span>}
          </span>}
          trailing={<Button disabled={busy || tunnel.managedLocally} onClick={() => onUse(tunnel.id)}
            aria-describedby={`${details}-${index}`} aria-label={t("cloudflareConnect.useNamed", { name: tunnel.name })}>{t("cloudflareConnect.use")}</Button>} />
      ))}
    </ListGroup>
    <p className={styles.note} id={createHintId}>{t("cloudflareConnect.createHint")}</p>
  </>;
}
