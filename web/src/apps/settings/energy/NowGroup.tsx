import { Zap } from "@/design/icons";
import { useCallback } from "react";
import { powerApi } from "@/api/power";
import { AppIcon, Card } from "@/design";
import { locale, t } from "@/i18n";
import { useResource } from "../useResource";
import { formatWatts, sourceNoteKey } from "./energyLogic";
import styles from "./Energy.module.css";

/** Current draw in watts, refreshed every 10 s, with a note on what the reading covers. */
export function NowGroup() {
  const load = useCallback(() => powerApi.now(), []);
  const now = useResource(load, 10_000);
  return (
    <Card padding="lg" className={styles.now}>
      <AppIcon icon={Zap} tone="yellow" size={56} />
      <div className={styles.nowText}>
        <p className={styles.nowLabel}>{t("settings.energy.now")}</p>
        <p className={styles.watts} aria-live="polite">{now.data ? formatWatts(now.data.watts, locale) : "…"}</p>
        <p className={styles.note}>
          {now.data ? t(sourceNoteKey(now.data.source, now.data.includesPeripherals)) : now.failed ? t("settings.energy.noReading") : ""}
        </p>
      </div>
    </Card>
  );
}
