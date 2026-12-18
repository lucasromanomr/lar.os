import { useState } from "react";
import { updatesApi } from "@/api/updates";
import type { WebRevisionDto } from "@/api/generated/WebRevisionDto";
import { AppIcon, Button, ListRow } from "@/design";
import { RefreshCw } from "@/design/icons";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import styles from "./General.module.css";

type Props = { web: WebRevisionDto; disabled: boolean; onChange: (revision: number) => void };

/** Changes only the served UI. Leave unsaved work open until the owner chooses to reload. */
export function WebUpdateRow({ web, disabled, onChange }: Props) {
  const { busy, error, run } = useAction();
  const [changed, setChanged] = useState(false);
  const switchTo = (revision: number) => {
    void run("web", async () => {
      await updatesApi.switchWeb(revision);
      setChanged(true);
      onChange(revision);
    });
  };
  const { available } = web;
  const locked = disabled || busy !== null;
  const actions = (
    <span className={styles.actions}>
      {changed && <Button size="sm" variant="primary" onClick={() => window.location.reload()}>{t("updateProgress.reload")}</Button>}
      {!changed && available !== null && (
        <Button size="sm" disabled={locked} onClick={() => switchTo(available)}>{t("settings.update.web.apply", { revision: available })}</Button>
      )}
      {!changed && web.current > 0 && <Button size="sm" disabled={locked} onClick={() => switchTo(0)}>{t("settings.update.web.restore")}</Button>}
    </span>
  );
  const hint = changed ? t("settings.update.web.ready") : busy ? t("settings.update.web.busy") : t("settings.update.web.hint");
  return (
    <ListRow leading={<AppIcon icon={RefreshCw} tone="green" size={30} />}
      title={web.current > 0 ? t("settings.update.web.current", { revision: web.current }) : t("settings.update.web.title")}
      subtitle={<span className={styles.webMessage}>{error ? <span className={styles.error} role="alert">{error}</span> : hint}</span>} trailing={actions} />
  );
}
