import type { CSSProperties } from "react";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { CATEGORY_ICON } from "./categoryIcons";
import { barSegments, CATEGORIES, totalBytes, usageOf } from "./dockerLogic";
import styles from "./Docker.module.css";

/** How much Docker holds: the total, what can be freed, a stacked bar and a tile per category. */
export function UsageOverview({ space }: { space: DockerSpaceDto }) {
  const total = totalBytes(space);
  const segments = barSegments(space);
  const size = (bytes: number) => formatBytes(bytes, locale);
  return (
    <section className={`${styles.overview} sq enter`}>
      <div className={styles.headline}>
        <p className={styles.eyebrow}>{t("settings.docker.total")}</p>
        <p className={styles.total}>{size(total)}</p>
        <p className={styles.reclaim} data-empty={space.reclaimableBytes === 0 || undefined}>
          {space.reclaimableBytes > 0 ? t("settings.docker.reclaimable", { size: size(space.reclaimableBytes) }) : t("settings.docker.nothing")}
        </p>
      </div>
      <div className={styles.stack} role="img" aria-label={t("settings.docker.barLabel")}>
        {segments.map((s) => (
          <span key={s.category.usage} data-tone={s.category.tone} className={styles.segment} style={{ flexBasis: `${s.percent}%` }} />
        ))}
      </div>
      <ul className={styles.tiles}>
        {CATEGORIES.map((category, i) => {
          const usage = usageOf(space, category);
          const Icon = CATEGORY_ICON[category.kind];
          const share = usage.sizeBytes > 0 ? (usage.reclaimableBytes / usage.sizeBytes) * 100 : 0;
          return (
            <li key={category.usage} className={`${styles.tile} sq enter-stagger`} data-tone={category.tone} style={{ "--i": i } as CSSProperties}>
              <span className={styles.tileHead}>
                <Icon size={16} className={styles.tileIcon} />
                <span className={styles.tileName}>{t(`settings.docker.legend.${category.usage}`)}</span>
              </span>
              <span className={styles.tileSize}>{size(usage.sizeBytes)}</span>
              <span className={styles.meter} aria-hidden><span style={{ width: `${Math.min(100, share)}%` }} /></span>
              <span className={styles.tileNote}>
                {usage.reclaimableBytes > 0 ? t("settings.docker.tileFree", { size: size(usage.reclaimableBytes) }) : t("settings.docker.tileClean")}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
