import previewStyles from "./Screenshots.module.css";
import { useState } from "react";
import { Sheet } from "@/design";
import { Maximize2 } from "@/design/icons";
import { t } from "@/i18n";
import styles from "./Detail.module.css";

type Props = { name: string; images: readonly string[]; captions?: readonly string[] };

/** A scrollable preview strip. Open an image at full resolution without leaving the Store. */
export function Screenshots({ name, images, captions }: Props) {
  const [zoom, setZoom] = useState(false);
  const [preview, setPreview] = useState<{ src: string; label: string; opener: HTMLButtonElement } | null>(null);
  const [failed, setFailed] = useState<Set<string>>(() => new Set());
  const close = () => {
    setPreview(null);
    setZoom(false);
  };
  if (images.every((src) => failed.has(src))) return null;
  return (
    <>
      <ul className={styles.shots} aria-label={t("apps.store.screenshots")}>
        {images.map((src, index) => {
          if (failed.has(src) || images.indexOf(src) !== index) return null;
          const label = captions?.[index] ?? t("apps.store.shot", { name, number: index + 1 });
          return (
            <li key={src} className={`${styles.shot} sq`}>
              <button type="button" className={previewStyles.expand} onClick={(event) => setPreview({ src, label, opener: event.currentTarget })}>
                <img src={src} alt={label} loading="lazy" referrerPolicy="no-referrer" onError={() => setFailed((previous) => new Set(previous).add(src))} />
                <Maximize2 aria-hidden="true" />
              </button>
            </li>
          );
        })}
      </ul>
      {preview && (
        <Sheet open onOpenChange={(open) => { if (!open) close(); }} title={preview.label} size="lg"
          onCloseAutoFocus={(event) => { event.preventDefault(); preview.opener.focus(); }} closeLabel={t("common.close")}>
          <div className={previewStyles.preview}>
            <button type="button" aria-label={t("apps.store.previewZoom")} aria-pressed={zoom} onClick={() => setZoom(!zoom)}
              onKeyDown={(event) => { if (event.key === "Escape") close(); }}>
              <img src={preview.src} alt={preview.label} referrerPolicy="no-referrer" />
            </button>
          </div>
        </Sheet>
      )}
    </>
  );
}
