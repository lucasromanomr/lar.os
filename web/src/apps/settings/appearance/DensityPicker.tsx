import type { CSSProperties } from "react";
import { DENSITY_ORDER, ListGroup, useDensity, type Density } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

// The preview exaggerates the difference so it reads at a glance.
const SCALE: Record<Density, number> = { large: 1.35, default: 1, compact: 0.75, small: 0.58, smallest: 0.45 };

/** Large, Default, Compact, Small or Smallest spacing, controls, title bars and Dock. Only on this device. */
export function DensityPicker() {
  const [density, setDensity] = useDensity();
  return (
    <ListGroup anchor="settings.appearance.density" title={t("settings.appearance.density")} footer={t("settings.appearance.density.hint")}>
      <div className={styles.cards} role="radiogroup" aria-label={t("settings.appearance.density")}>
        {DENSITY_ORDER.map((d) => (
          <button key={d} type="button" role="radio" aria-checked={density === d} className={styles.option} onClick={() => setDensity(d)}>
            <span className={`${styles.sample} sq`} aria-hidden="true">
              <span className={styles.rows} style={{ "--d": SCALE[d] } as CSSProperties}>
                <i />
                <i />
                <i />
              </span>
            </span>
            <span className={styles.name}>{t(`settings.density.${d}`)}</span>
          </button>
        ))}
      </div>
    </ListGroup>
  );
}
