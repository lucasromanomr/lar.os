import { Globe } from "@/design/icons";
import { useEffect } from "react";
import type { Link } from "@/api/links";
import { AppIcon, ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { linkMenuItems } from "../common/links/LinkMenu";
import { toneFor } from "../common/links/linkVisual";
import { loadLinks, useLinks } from "../common/links/linksStore";
import styles from "./Handheld.module.css";

/** Link shortcuts after the apps on the home screen; a long press edits or removes one. */
export function HomeLinks({ onEdit }: { onEdit: (link: Link) => void }) {
  const { links } = useLinks();
  useEffect(() => {
    loadLinks().catch(() => undefined);
  }, []);
  if (links.length === 0) return null;
  return (
    <ul className={styles.grid} aria-label={t("links.title.plural")}>
      {links.map((link) => (
        <li key={link.id}>
          <ContextMenuArea items={linkMenuItems(link, onEdit)}>
            <a className={styles.gridApp} href={link.url} target="_blank" rel="noopener noreferrer">
              <AppIcon icon={Globe} tone={toneFor(link.url)} size={62} />
              <span className={styles.gridLabel}>{link.title}</span>
            </a>
          </ContextMenuArea>
        </li>
      ))}
    </ul>
  );
}
