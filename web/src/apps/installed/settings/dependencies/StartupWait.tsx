import { useEffect, useState } from "react";
import { dependencyApi } from "@/api/appDependencies";
import { t } from "@/i18n";
import styles from "../../Installed.module.css";

/** Only a slow manual start needs a live explanation. Stop when its request ends. */
export function StartupWait({ appId }: { appId: string }) {
  const [waiting, setWaiting] = useState<string | null>(null);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    let timer: ReturnType<typeof setTimeout>;
    const read = async () => {
      const status = await dependencyApi.get(appId, signal).catch(() => null);
      if (signal.aborted) return;
      setWaiting(status?.waitingFor ?? null);
      timer = setTimeout(() => void read(), 1_000);
    };
    timer = setTimeout(() => void read(), 500);
    return () => { clearTimeout(timer); controller.abort(); };
  }, [appId]);
  return waiting ? <p role="status" className={styles.notice}>{t("installed.dependencies.waiting", { app: waiting })}</p> : null;
}
