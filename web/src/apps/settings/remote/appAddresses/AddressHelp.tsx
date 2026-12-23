import { useId, useState } from "react";
import { Button } from "@/design";
import { t } from "@/i18n";
import styles from "./AppAddressRow.module.css";

/** Shows optional setup guidance in a keyboard-accessible disclosure. */
export function AddressHelp() {
  const id = useId();
  const [open, setOpen] = useState(false);
  return <span className={styles.help}>
    <Button variant="plain" size="sm" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
      {t("appAddresses.learnMore")}
    </Button>
    <span id={id} className={styles.guidance} hidden={!open}>
      <span>{t("appAddresses.access")}</span>
      <span>{t("appAddresses.limit")}</span>
      <span>{t("appAddresses.phones")}</span>
      <span>{t("appAddresses.homeAssistant")}</span>
    </span>
  </span>;
}
