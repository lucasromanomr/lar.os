import { FONTS, ListGroup, useFont } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

/** Nunito, Inter or the system font, each shown in itself. Only on this device. */
export function FontPicker() {
  const [font, setFont] = useFont();
  return (
    <ListGroup anchor="settings.appearance.font" title={t("settings.appearance.font")} footer={t("settings.appearance.font.hint")}>
      <div className={styles.cards} role="radiogroup" aria-label={t("settings.appearance.font")}>
        {FONTS.map((f) => (
          <button key={f} type="button" role="radio" aria-checked={font === f} className={styles.option} data-font-sample={f} onClick={() => setFont(f)}>
            <span className={`${styles.sample} sq`} aria-hidden="true">Aa</span>
            <span className={styles.name}>{t(`settings.font.${f}`)}</span>
          </button>
        ))}
      </div>
    </ListGroup>
  );
}
