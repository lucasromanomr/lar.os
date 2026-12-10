import type { IconComponent } from "@/design/icons";
import styles from "./FileIcon.module.css";

/** A folder drawn for LarOS: back sheet with a tab, lighter front sheet. Colours come from the tone. */
export function FolderGlyph() {
  return (
    <svg viewBox="0 0 64 52" className={styles.folder} aria-hidden="true">
      <path className={styles.folderBack} d="M4 8.5A4.5 4.5 0 0 1 8.5 4h15.2a4.5 4.5 0 0 1 3.3 1.45L30.4 9H55.5A4.5 4.5 0 0 1 60 13.5V44a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4Z" />
      <path className={styles.folderFront} d="M4 18.5A4.5 4.5 0 0 1 8.5 14h47a4.5 4.5 0 0 1 4.5 4.5V44a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4Z" />
    </svg>
  );
}

/** A sheet of paper with a folded corner and the kind's glyph in the middle. */
export function DocumentGlyph({ icon: Icon }: { icon: IconComponent }) {
  return (
    <span className={styles.document}>
      <svg viewBox="0 0 48 60" className={styles.paper} aria-hidden="true">
        <path className={styles.sheet} d="M6 2h25l15 15v37a4 4 0 0 1-4 4H6a4 4 0 0 1-4-4V6a4 4 0 0 1 4-4Z" />
        <path className={styles.fold} d="M31 2v11a4 4 0 0 0 4 4h11" />
      </svg>
      <Icon className={styles.badge} strokeWidth={2} aria-hidden="true" />
    </span>
  );
}
