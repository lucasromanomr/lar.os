import { t } from "@/i18n";
import styles from "../Remote.module.css";

/** Shared consent text for setup and for enabling addresses on a known name. */
export function ExposureNotice({ service }: { service?: string | null }) {
  return <>
    <p className={styles.note}>{t("appAddresses.exposure")}</p>
    {service !== undefined && <>
      <p className={styles.note}>{t("appAddresses.adopt", { service: service ?? "" })}</p>
      <p className={styles.note}>{t("appAddresses.access")}</p>
    </>}
  </>;
}
