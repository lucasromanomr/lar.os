import { t } from "@/i18n";
import { useTags } from "../hooks/useTags";
import { TAG_TONE } from "../lib/tags";
import styles from "./TagDots.module.css";

/** Small overlapping colour dots for an item's tags, as Finder draws them; nothing when untagged. */
export function TagDots({ path }: { path: string }) {
  const tags = useTags(path);
  if (tags.length === 0) return null;
  const names = tags.map((c) => t(`files.tags.${c}`)).join(", ");
  return (
    <span className={styles.dots} role="img" aria-label={t("files.tags.label", { names })}>
      {tags.map((color) => <span key={color} className={styles.dot} data-tone={TAG_TONE[color]} />)}
    </span>
  );
}
