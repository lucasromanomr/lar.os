import { type CSSProperties, useState } from "react";
import { APPS } from "@/apps/registry";
import { AppIcon, SearchField } from "@/design";
import { t } from "@/i18n";
import { filterApps } from "./filterApps";
import styles from "./Launcher.module.css";

type Props = { onOpen: (id: string) => void; onClose: () => void };

/** Full-screen grid of every app with a search field, over a blurred desktop. */
export function Launcher({ onOpen, onClose }: Props) {
  const [query, setQuery] = useState("");
  const apps = filterApps(APPS, query, (app) => t(app.titleKey));
  return (
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Escape/backdrop close a modal dialog
    <div
      className={styles.launcher}
      role="dialog"
      aria-modal="true"
      aria-label={t("shell.launcher")}
      onClick={(event) => event.target === event.currentTarget && onClose()}
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose();
        if (event.key === "Enter" && apps[0]) onOpen(apps[0].id);
      }}
    >
      <SearchField
        className={styles.search}
        value={query}
        onChange={setQuery}
        placeholder={t("shell.searchApps")}
        clearLabel={t("common.clear")}
        autoFocus
      />
      <ul className={styles.grid}>
        {apps.map((app, index) => (
          <li key={app.id} className="enter-stagger" style={{ "--i": index } as CSSProperties}>
            <button type="button" className={styles.app} onClick={() => onOpen(app.id)}>
              <AppIcon icon={app.icon} tone={app.tone} size={72} />
              <span>{t(app.titleKey)}</span>
            </button>
          </li>
        ))}
      </ul>
      {apps.length === 0 && <p className={styles.empty}>{t("shell.noApps")}</p>}
    </div>
  );
}
