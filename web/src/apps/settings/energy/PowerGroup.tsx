import { Power, RotateCcw } from "@/design/icons";
import { useState } from "react";
import type { PowerActionDto } from "@/api/generated/PowerActionDto";
import { powerApi } from "@/api/power";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import styles from "./Energy.module.css";

/** Restart and shut down now, each behind a confirmation. */
export function PowerGroup() {
  const [confirming, setConfirming] = useState<PowerActionDto | null>(null);
  const [sent, setSent] = useState<PowerActionDto | null>(null);
  const action = useAction();

  const confirm = async () => {
    const chosen = confirming;
    if (!chosen) return;
    setConfirming(null);
    if (await action.run(chosen, () => powerApi.act(chosen))) setSent(chosen);
  };

  const footer = action.error ?? (sent ? t(`settings.energy.power.sent.${sent}`) : t("settings.energy.power.hint"));
  return (
    <>
      <ListGroup anchor="settings.energy.power" title={t("settings.energy.power")} footer={<span className={action.error ? styles.error : undefined}>{footer}</span>}>
        <ListRow leading={<AppIcon icon={RotateCcw} tone="orange" size={30} />} title={t("settings.energy.restart")}
          trailing={<Button size="sm" disabled={action.busy !== null || sent !== null} onClick={() => setConfirming("restart")}>{t("settings.energy.restart")}</Button>} />
        <ListRow leading={<AppIcon icon={Power} tone="red" size={30} />} title={t("settings.energy.shutdown")}
          trailing={<Button size="sm" variant="danger" disabled={action.busy !== null || sent !== null} onClick={() => setConfirming("shutdown")}>{t("settings.energy.shutdown")}</Button>} />
      </ListGroup>
      <Dialog open={confirming !== null} onOpenChange={(open) => !open && setConfirming(null)}
        title={t(confirming === "shutdown" ? "settings.energy.confirm.shutdown" : "settings.energy.confirm.restart")}
        description={t(confirming === "shutdown" ? "settings.energy.confirm.shutdownBody" : "settings.energy.confirm.restartBody")}
        actions={<>
          <Button variant="plain" onClick={() => setConfirming(null)}>{t("settings.cancel")}</Button>
          <Button variant={confirming === "shutdown" ? "danger" : "primary"} onClick={() => void confirm()}>
            {t(confirming === "shutdown" ? "settings.energy.shutdown" : "settings.energy.restart")}
          </Button>
        </>} />
    </>
  );
}
