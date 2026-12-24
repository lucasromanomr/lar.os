import { Toggle } from "@/design";
import { t } from "@/i18n";
import styles from "../Remote.module.css";

type Props = { checked: boolean; disabled: boolean; onChange: (checked: boolean) => void };

/** Lets the person choose which apps will get an address when activating the wildcard. */
export function AutoAddressChoice({ checked, disabled, onChange }: Props) {
  const label = t("appAddresses.autoNewApps");
  return <>
    <label className={styles.switchRow}>
      {label}
      <Toggle label={label} checked={checked} disabled={disabled} onChange={onChange} />
    </label>
    <p className={styles.note}>{t(checked ? "appAddresses.autoAtSetup" : "appAddresses.manualAtSetup")}</p>
  </>;
}
