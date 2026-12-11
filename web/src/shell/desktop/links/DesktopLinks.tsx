import { Plus } from "@/design/icons";
import { useEffect, useState } from "react";
import type { Link } from "@/api/links";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { LinkDialog } from "../../common/links/LinkDialog";
import { linkMenuItems } from "../../common/links/LinkMenu";
import { LinkPicture } from "../../common/links/LinkPicture";
import { hostOf } from "../../common/links/linkVisual";
import { loadLinks, useLinks } from "../../common/links/linksStore";
import { serverUrl, useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import styles from "./DesktopLinks.module.css";

/** Editing state: closed, adding, or the link being edited. */
type Editing = null | "new" | Link;

/**
 * Link shortcuts on the desktop, in a column under the server pill like icons on a Mac desktop.
 * A click opens the address in a new tab; right-click edits or removes; the last tile adds one.
 */
export function DesktopLinks() {
  const { links } = useLinks();
  useServerAddresses();
  const [editing, setEditing] = useState<Editing>(null);
  useEffect(() => {
    // A failed load leaves the column with only the add tile; the next sign-in tries again.
    loadLinks().catch(() => undefined);
  }, []);

  return (
    <nav className={styles.column} aria-label={t("links.title.plural")}>
      <ul className={styles.list}>
        {links.map((link) => (
          <li key={link.id}>
            <ContextMenuArea items={linkMenuItems(link, setEditing)}>
              <a className={styles.tile} href={serverUrl(link.url)} target="_blank" rel="noopener noreferrer" title={hostOf(link.url)}>
                <LinkPicture link={link} size={52} />
                <span className={styles.label}>{link.title}</span>
              </a>
            </ContextMenuArea>
          </li>
        ))}
        <li>
          <button type="button" className={`${styles.tile} ${styles.add}`} onClick={() => setEditing("new")}>
            <span className={`${styles.plus} sq`} aria-hidden="true">
              <Plus />
            </span>
            <span className={styles.label}>{t("links.add")}</span>
          </button>
        </li>
      </ul>
      {editing && <LinkDialog link={editing === "new" ? undefined : editing} onClose={() => setEditing(null)} />}
    </nav>
  );
}
