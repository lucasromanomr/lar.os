import type { CSSProperties } from "react";
import { Info, LogOut, Moon, Settings, Sun, SunMoon } from "@/design/icons";
import { ACCENTS, type Theme, cx, useAppearance } from "@/design";
import { t } from "@/i18n";
import { NowPlaying } from "../common/player";
import styles from "./Desktop.module.css";

const THEME_ICONS = { auto: SunMoon, light: Sun, dark: Moon } as const;

type Props = { username: string; onAbout: () => void; onSettings: () => void; onSignOut: () => void };

/** Quick settings: the player while music plays, theme, accent colour, and account actions. */
export function ControlCenter({ username, onAbout, onSettings, onSignOut }: Props) {
  const [appearance, setAppearance] = useAppearance();
  return (
    <div className={styles.controlCenter}>
      <NowPlaying />
      <p className={styles.ccHeading}>{t("settings.appearance.theme")}</p>
      <div className={styles.themeRow} role="radiogroup" aria-label={t("settings.appearance.theme")}>
        {(Object.keys(THEME_ICONS) as Theme[]).map((theme) => {
          const Icon = THEME_ICONS[theme];
          return (
            <button
              key={theme}
              type="button"
              role="radio"
              aria-checked={appearance.theme === theme}
              className={cx(styles.themeTile, "sq")}
              onClick={() => setAppearance({ theme })}
            >
              <Icon aria-hidden="true" />
              <span>{t(`settings.theme.${theme}`)}</span>
            </button>
          );
        })}
      </div>
      <p className={styles.ccHeading}>{t("settings.appearance.accent")}</p>
      <div className={styles.accentRow} role="radiogroup" aria-label={t("settings.appearance.accent")}>
        {ACCENTS.map((accent) => (
          <button
            key={accent}
            type="button"
            role="radio"
            aria-checked={appearance.accent === accent}
            aria-label={t(`settings.accent.${accent}`)}
            title={t(`settings.accent.${accent}`)}
            className={styles.swatch}
            style={{ "--swatch": `var(--swatch-${accent})` } as CSSProperties}
            onClick={() => setAppearance({ accent })}
          />
        ))}
      </div>
      <div className={styles.ccActions}>
        <button type="button" className={styles.ccAction} onClick={onSettings}>
          <Settings aria-hidden="true" /> {t("apps.settings")}
        </button>
        <button type="button" className={styles.ccAction} onClick={onAbout}>
          <Info aria-hidden="true" /> {t("apps.about")}
        </button>
        <button type="button" className={styles.ccAction} onClick={onSignOut}>
          <LogOut aria-hidden="true" /> {t("shell.signOut", { user: username })}
        </button>
      </div>
    </div>
  );
}
