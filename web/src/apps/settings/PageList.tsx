import { AppIcon, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { PAGES, SECTIONS } from "./pages";
import styles from "./Settings.module.css";

/** iPhone first screen of Settings: grouped rows that open a page. */
export function PageList({ onOpen }: { onOpen: (id: string) => void }) {
  return (
    <div className={`${styles.page} ${styles.pageList}`}>
      {SECTIONS.map((section) => (
        <ListGroup key={section.id} title={t(section.titleKey)}>
          {PAGES.filter((p) => p.section === section.id).map((p) => (
            <ListRow key={p.id} leading={<AppIcon icon={p.icon} tone={p.tone} size={30} />} title={t(p.titleKey)} onClick={() => onOpen(p.id)} />
          ))}
        </ListGroup>
      ))}
    </div>
  );
}
