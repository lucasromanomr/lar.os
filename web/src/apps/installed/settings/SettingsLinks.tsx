import { ListGroup, ListRow, Section } from "@/design";
import { t } from "@/i18n";
import { PAGE_ICONS } from "./pageIcons";
import { pageTitle, SETTINGS_PAGES, type SettingsPage } from "./pages";
import styles from "./AppSettings.module.css";

/** The app's settings as a list on its page; each row opens the settings sheet at that part. */
export function SettingsLinks({ onOpen }: { onOpen: (page: SettingsPage) => void }) {
  return (
    <Section inset={false} title={t("installed.settings.title")}>
      <ListGroup>
        {SETTINGS_PAGES.map((page) => (
          <ListRow
            key={page}
            leading={<span className={styles.linkIcon}>{PAGE_ICONS[page]}</span>}
            title={t(pageTitle(page))}
            subtitle={t(`installed.settings.summary.${page}`)}
            onClick={() => onOpen(page)}
          />
        ))}
      </ListGroup>
    </Section>
  );
}
