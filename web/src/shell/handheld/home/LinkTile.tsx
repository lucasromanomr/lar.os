import { Globe } from "@/design/icons";
import type { Link } from "@/api/links";
import { AppIcon, ContextMenuArea } from "@/design";
import { linkMenuItems } from "../../common/links/LinkMenu";
import { toneFor } from "../../common/links/linkVisual";
import styles from "../Handheld.module.css";

/** A link shortcut on the home screen; a tap opens the address, a long press edits or removes it. */
export function LinkTile({ link, onEdit }: { link: Link; onEdit: (link: Link) => void }) {
  return (
    <ContextMenuArea items={linkMenuItems(link, onEdit)}>
      <a className={styles.gridApp} href={link.url} target="_blank" rel="noopener noreferrer">
        <AppIcon icon={Globe} tone={toneFor(link.url)} size={62} />
        <span className={styles.gridLabel}>{link.title}</span>
      </a>
    </ContextMenuArea>
  );
}
