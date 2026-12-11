import { Layers, Maximize2, PanelBottom, Sparkles } from "@/design/icons";
import type { CSSProperties } from "react";
import { ACCENTS, AppIcon, ListGroup, ListRow, THEMES, Toggle, cx, radioGroupItems, useAnimations, useAppearance, useMediaQuery } from "@/design";
import { t } from "@/i18n";
import { useFullscreenMaximize } from "@/shell/common/fullscreenMaximize";
import { changeAppearance } from "@/shell/common/serverSettings";
import { useServerSettings } from "@/shell/common/useServerSettings";
import { DEFAULT_WALLPAPER } from "@/shell/common/wallpapers";
import { WallpaperPicker } from "./appearance/WallpaperPicker";
import { DensityPicker } from "./appearance/DensityPicker";
import { IconSizePicker } from "./appearance/IconSizePicker";
import { IconPackPicker } from "./appearance/IconPackPicker";
import { FontPicker } from "./appearance/FontPicker";
import styles from "./Settings.module.css";

/**
 * Theme, accent colour, wallpaper, reduced transparency and Dock magnification. Applies instantly and is
 * stored on the server, so every device follows. Animations and, on touch devices, full screen
 * when maximized are the exceptions: they apply to this device only.
 */
export function AppearancePage() {
  const settings = useServerSettings();
  const [appearance] = useAppearance();
  const [animations, setAnimations] = useAnimations();
  const [fullscreen, setFullscreen] = useFullscreenMaximize();
  const touch = useMediaQuery("(any-pointer: coarse)");
  const setAppearance = changeAppearance;
  const themeItem = radioGroupItems(THEMES, appearance.theme, (theme) => setAppearance({ theme }));
  const accentItem = radioGroupItems(ACCENTS, appearance.accent, (accent) => setAppearance({ accent }));
  return (
    <div className={styles.page}>
      <ListGroup title={t("settings.appearance.theme")}>
        <div className={styles.themes} role="radiogroup" aria-label={t("settings.appearance.theme")}>
          {THEMES.map((theme) => (
            <button key={theme} type="button" {...themeItem(theme)} className={styles.themeOption}>
              <span className={cx(styles.themePreview, "sq")} data-preview={theme} aria-hidden="true">
                <i style={{ left: "8%", top: "12%", width: "30%", height: "46%" }} />
                <i style={{ right: "8%", top: "12%", width: "16%", height: "24%" }} />
                <i style={{ left: "34%", bottom: "8%", width: "32%", height: "12%" }} />
              </span>
              {t(`settings.theme.${theme}`)}
            </button>
          ))}
        </div>
      </ListGroup>
      <ListGroup title={t("settings.appearance.accent")}>
        <div className={styles.swatches} role="radiogroup" aria-label={t("settings.appearance.accent")}>
          {ACCENTS.map((accent) => (
            <button key={accent} type="button" {...accentItem(accent)}
              aria-label={t(`settings.accent.${accent}`)} title={t(`settings.accent.${accent}`)}
              className={styles.swatch} data-swatch={accent} style={{ "--swatch": `var(--swatch-${accent})` } as CSSProperties} />
          ))}
        </div>
      </ListGroup>
      <WallpaperPicker selected={settings?.wallpaper ?? DEFAULT_WALLPAPER} />
      <FontPicker />
      <DensityPicker />
      <IconSizePicker />
      <IconPackPicker />
      <ListGroup title={t("settings.appearance.desktop")}>
        <ListRow leading={<AppIcon icon={Layers} tone="teal" size={30} />} title={t("settings.appearance.reduceTransparency")}
          subtitle={t("settings.appearance.reduceTransparency.hint")}
          trailing={<Toggle label={t("settings.appearance.reduceTransparency")} checked={appearance.reduceTransparency} onChange={(v) => setAppearance({ reduceTransparency: v })} />} />
        <ListRow leading={<AppIcon icon={PanelBottom} tone="blue" size={30} />} title={t("settings.appearance.dockMagnification")}
          trailing={<Toggle label={t("settings.appearance.dockMagnification")} checked={appearance.dockMagnification} onChange={(v) => setAppearance({ dockMagnification: v })} />} />
        {touch && (
          <ListRow leading={<AppIcon icon={Maximize2} tone="indigo" size={30} />} title={t("settings.appearance.fullscreenMaximize")}
            subtitle={t("settings.appearance.fullscreenMaximize.hint")}
            trailing={<Toggle label={t("settings.appearance.fullscreenMaximize")} checked={fullscreen} onChange={setFullscreen} />} />
        )}
      </ListGroup>
      <ListGroup title={t("settings.appearance.motion")}>
        <ListRow leading={<AppIcon icon={Sparkles} tone="pink" size={30} />} title={t("settings.appearance.animations")}
          subtitle={t("settings.appearance.animations.hint")}
          trailing={<Toggle label={t("settings.appearance.animations")} checked={animations} onChange={setAnimations} />} />
      </ListGroup>
    </div>
  );
}
