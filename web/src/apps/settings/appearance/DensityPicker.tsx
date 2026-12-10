import type { CSSProperties } from "react";
import { ListGroup, useDensity, type Density } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

// Shown smallest to largest; the preview exaggerates the difference so it reads at a glance.
const ORDER: readonly Density[] = ["compact", "default", "large"];
const SCALE: Record<Density, number> = { compact: 0.7, default: 1, large: 1.35 };

/** Compact, Default or Large spacing, controls, title bars and Dock. Only on this device. */
export function DensityPicker() {
  const [density, setDensity] = useDensity();
  return (
    <ListGroup title={t("settings.appearance.density")} footer={t("settings.appearance.density.hint")}>
      <div className={styles.cards} role="radiogroup" aria-label={t("settings.appearance.density")}>
        {ORDER.map((d) => (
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
