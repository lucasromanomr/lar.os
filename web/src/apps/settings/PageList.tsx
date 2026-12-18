import { AppIcon, ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { ProfileCard } from "./account/ProfileCard";
import { SECTIONS, visiblePages } from "./pages";
import { SearchResults, SettingsSearch, type SearchProps } from "./SettingsSearch";
import styles from "./Settings.module.css";

/** iPhone first screen of Settings: grouped rows that open a page. */
export function PageList({ onOpen, search }: { onOpen: (id: string) => void; search: SearchProps }) {
  const pages = visiblePages();
  return (
    <div className={`${styles.page} ${styles.pageList}`}>
      <SettingsSearch {...search} />
      {search.query.trim() ? <SearchResults {...search} /> : <>
        <div className={styles.profileCard}>
          <ProfileCard selected={false} onOpen={() => onOpen("account")} />
        </div>
        {SECTIONS.filter((section) => pages.some((p) => p.section === section.id)).map((section) => (
          <ListGroup key={section.id} title={t(section.titleKey)}>
            {pages.filter((p) => p.section === section.id).map((p) => (
              <ListRow key={p.id} leading={<AppIcon icon={p.icon} tone={p.tone} size={30} />} title={t(p.titleKey)} onClick={() => onOpen(p.id)} />
            ))}
          </ListGroup>
        ))}
      </>}
    </div>
  );
}
