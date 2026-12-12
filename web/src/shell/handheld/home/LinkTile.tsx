import type { Link } from "@/api/links";
import { ContextMenuArea } from "@/design";
import { linkMenuItems } from "../../common/links/LinkMenu";
import { LinkPicture } from "../../common/links/LinkPicture";
import { serverUrl, useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import styles from "../Handheld.module.css";

/** A link shortcut on the home screen; a tap opens the address, a long press edits or removes it. */
export function LinkTile({ link, onEdit }: { link: Link; onEdit: (link: Link) => void }) {
  useServerAddresses();
  return (
    <ContextMenuArea items={linkMenuItems(link, onEdit)}>
      <a className={styles.gridApp} href={serverUrl(link.url)} target="_blank" rel="noopener noreferrer">
        <LinkPicture link={link} size="var(--tile-size)" />
        <span className={styles.gridLabel}>{link.title}</span>
      </a>
    </ContextMenuArea>
  );
}
