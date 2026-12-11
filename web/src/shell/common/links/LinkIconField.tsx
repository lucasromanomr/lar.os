import { Globe } from "@/design/icons";
import { AppIcon, Segmented, TextField } from "@/design";
import { t } from "@/i18n";
import { useDebounced } from "@/lib/useDebounced";
import { type LinkIconKind, linkPreviewSrc, normalizeUrl, toneFor } from "./linkVisual";
import styles from "./Links.module.css";

type Props = {
  /** The link's address as typed. */
  url: string;
  icon: LinkIconKind;
  onIcon: (icon: LinkIconKind) => void;
  /** The picture's address as typed, for an `image` icon. */
  iconUrl: string;
  onIconUrl: (url: string) => void;
};

/**
 * The picture a link tile shows, with a live preview: the site's own icon (fetched by the
 * server), a picture at another address, or a plain coloured tile. The preview waits until
 * typing pauses, so the server is not asked on every key.
 */
export function LinkIconField({ url, icon, onIcon, iconUrl, onIconUrl }: Props) {
  const preview = useDebounced(linkPreviewSrc(normalizeUrl(url), icon, normalizeUrl(iconUrl)), 500);
  const options = [
    { value: "favicon" as const, label: t("links.icon.favicon") },
    { value: "image" as const, label: t("links.icon.image") },
    { value: "glyph" as const, label: t("links.icon.glyph") },
  ];
  return (
    <div className={styles.iconField}>
      <div className={styles.iconRow}>
        <AppIcon icon={Globe} tone={toneFor(normalizeUrl(url))} size={52} src={preview} />
        <Segmented label={t("links.icon")} options={options} value={icon} onChange={onIcon} className={styles.iconChoice} />
      </div>
      {icon === "image" && (
        <TextField
          label={t("links.icon.imageUrl")}
          value={iconUrl}
          inputMode="url"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          placeholder="https://example.com/logo.png"
          onChange={(e) => onIconUrl(e.currentTarget.value)}
        />
      )}
      <p className={styles.iconHint}>{t(icon === "glyph" ? "links.icon.glyphHint" : "links.icon.hint")}</p>
    </div>
  );
}
