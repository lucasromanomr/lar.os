import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import type { Link } from "@/api/links";
import type { LinkAction } from "../../common/links/useLinkActions";
import { ContextMenuArea } from "@/design";
import { linkMenuItems } from "../../common/links/LinkMenu";
import { LinkPicture } from "../../common/links/LinkPicture";
import { followLink, linkAddress } from "../../common/links/openLink";
import { useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import styles from "../Handheld.module.css";

/** A link shortcut on the home screen; a tap opens the address, a long press edits or removes it. */
export function LinkTile({ link, onAction }: { link: Link; onAction: LinkAction }) {
  useServerAddresses();
  useAppsOverview();
  return (
    <ContextMenuArea items={linkMenuItems(link, onAction)}>
      <a className={styles.gridApp} href={linkAddress(link) ?? "#"} onClick={(event) => followLink(event, link)} target="_blank" rel="noopener noreferrer">
        <LinkPicture link={link} size="var(--tile-size)" />
        <span className={styles.gridLabel}>{link.title}</span>
      </a>
    </ContextMenuArea>
  );
}
