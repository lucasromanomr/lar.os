import { LayoutGrid } from "@/design/icons";
import { AppIcon, ICON_SCALE, ICON_SIZE_ORDER, ListGroup, useIconSize } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

/** Extra large to extra small icons on the desktop, in the Dock and on the home screen. Only on this device. */
export function IconSizePicker() {
  const [size, setSize] = useIconSize();
  return (
    <ListGroup title={t("settings.appearance.iconSize")} footer={t("settings.appearance.iconSize.hint")}>
      <div className={styles.cards} role="radiogroup" aria-label={t("settings.appearance.iconSize")}>
        {ICON_SIZE_ORDER.map((s) => (
          <button key={s} type="button" role="radio" aria-checked={size === s} className={styles.option} onClick={() => setSize(s)}>
            <span className={`${styles.sample} sq`} aria-hidden="true">
              <AppIcon icon={LayoutGrid} tone="blue" size={Math.round(40 * ICON_SCALE[s])} shadow />
            </span>
            <span className={styles.name}>{t(`settings.iconSize.${s}`)}</span>
          </button>
        ))}
      </div>
    </ListGroup>
  );
}
