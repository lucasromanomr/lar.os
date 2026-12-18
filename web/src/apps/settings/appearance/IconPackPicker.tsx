import { ICON_PACKS, IconPackSample, ListGroup, useIconPack } from "@/design";
import { t } from "@/i18n";
import styles from "./ChoiceCards.module.css";

/** The icon packs, each card drawing a few icons in its own style. Only on this device. */
export function IconPackPicker() {
  const [pack, setPack] = useIconPack();
  return (
    <ListGroup anchor="settings.appearance.iconPack" title={t("settings.appearance.iconPack")} footer={t("settings.appearance.iconPack.hint")}>
      <div className={styles.cards} role="radiogroup" aria-label={t("settings.appearance.iconPack")}>
        {ICON_PACKS.map((p) => (
          <button key={p} type="button" role="radio" aria-checked={pack === p} className={styles.option} onClick={() => setPack(p)}>
            <span className={`${styles.sample} ${styles.glyphs} sq`} aria-hidden="true">
              <IconPackSample pack={p} />
            </span>
            <span className={styles.name}>{t(`settings.iconPack.${p}`)}</span>
          </button>
        ))}
      </div>
    </ListGroup>
  );
}
