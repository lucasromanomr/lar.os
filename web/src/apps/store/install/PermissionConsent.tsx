import { Toggle } from "@/design";
import { t } from "@/i18n";
import styles from "./Install.module.css";

type Props = {
  checked: boolean;
  onChange: (checked: boolean) => void;
};

/**
 * The switch that allows an app's host-level permissions. LarOS refuses to install or update
 * such an app until it is on; the permissions sent back are the ones listed above it.
 */
export function PermissionConsent({ checked, onChange }: Props) {
  return (
    <label className={styles.consent}>
      <Toggle checked={checked} onChange={onChange} label={t("apps.store.consent.label")} />
      <span>{t("apps.store.consent.label")}</span>
    </label>
  );
}
