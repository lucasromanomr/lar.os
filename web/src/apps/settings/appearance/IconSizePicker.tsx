import { type IconComponent, LayoutGrid, PanelBottom } from "@/design/icons";
import { AppIcon, ICON_SCALE, ICON_SIZE_ORDER, type IconSize, ListGroup, useDockIconSize, useIconSize } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

type SizeCardsProps = { label: string; icon: IconComponent; size: IconSize; onChange: (size: IconSize) => void };

/** Extra large to extra small, each card showing an icon at that size. */
function SizeCards({ label, icon, size, onChange }: SizeCardsProps) {
  return (
    <>
      <p className={styles.subtitle}>{label}</p>
      <div className={styles.cards} role="radiogroup" aria-label={label}>
        {ICON_SIZE_ORDER.map((s) => (
          <button key={s} type="button" role="radio" aria-checked={size === s} className={styles.option} onClick={() => onChange(s)}>
            <span className={`${styles.sample} sq`} aria-hidden="true">
              <AppIcon icon={icon} tone="blue" size={Math.round(40 * ICON_SCALE[s])} shadow />
            </span>
            <span className={styles.name}>{t(`settings.iconSize.${s}`)}</span>
          </button>
        ))}
      </div>
    </>
  );
}

/** Two sizes, only on this device: the icons on the desktop and home screen, and the Dock's. */
export function IconSizePicker() {
  const [desk, setDesk] = useIconSize();
  const [dock, setDock] = useDockIconSize();
  return (
    <ListGroup anchor="settings.appearance.iconSize" title={t("settings.appearance.iconSize")} footer={t("settings.appearance.iconSize.hint")}>
      <SizeCards label={t("settings.appearance.iconSize.desktop")} icon={LayoutGrid} size={desk} onChange={setDesk} />
      <SizeCards label={t("settings.appearance.iconSize.dock")} icon={PanelBottom} size={dock} onChange={setDock} />
    </ListGroup>
  );
}
