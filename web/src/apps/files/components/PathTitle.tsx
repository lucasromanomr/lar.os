import { ChevronDown, Folder, House } from "@/design/icons";
import { Menu, type MenuItem } from "@/design";
import { t } from "@/i18n";
import type { HistoryNav } from "../hooks/useHistoryNav";
import { crumbs } from "../lib/path";
import styles from "./PathTitle.module.css";

export type PathTitleProps = { path: string; title: string; nav: HistoryNav };

/** The folder name as a button; its menu lists the enclosing folders up to Home. */
export function PathTitle({ path, title, nav }: PathTitleProps) {
  const parents = crumbs(path).slice(0, -1).reverse();
  if (parents.length === 0) return <h2 className={styles.title}>{title}</h2>;
  const items: MenuItem[] = parents.map((crumb) => ({
    label: crumb.name || t("files.home"),
    icon: crumb.path ? <Folder aria-hidden="true" /> : <House aria-hidden="true" />,
    onSelect: () => nav.go({ kind: "dir", path: crumb.path }),
  }));
  return (
    <Menu
      items={items}
      trigger={
        <button type="button" className={styles.button} aria-label={`${t("files.path")}: ${title}`}>
          <h2 className={styles.title}>{title}</h2>
          <ChevronDown className={styles.chevron} aria-hidden="true" />
        </button>
      }
    />
  );
}
