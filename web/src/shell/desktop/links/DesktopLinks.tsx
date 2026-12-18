import { Plus } from "@/design/icons";
import { useEffect, useState } from "react";
import { t } from "@/i18n";
import { LinkDialog } from "../../common/links/LinkDialog";
import { loadLinks } from "../../common/links/linksStore";
import { useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import { ADD_LINK_CELL, cellToPoint } from "../icons/grid";
import styles from "./DesktopLinks.module.css";

/**
 * The tile that adds a link shortcut, in the desktop grid's first cell under the server pill.
 * The links themselves are desktop icons (DesktopIcons): they open, drag and edit like apps.
 */
export function DesktopLinks({ showTile }: { showTile: boolean }) {
  useServerAddresses();
  const [adding, setAdding] = useState(false);
  useEffect(() => {
    // A failed load leaves only the add tile; the next sign-in tries again.
    loadLinks().catch(() => undefined);
  }, []);
  const { x, y } = cellToPoint(ADD_LINK_CELL);

  return (
    <>
      {showTile && <button type="button" className={`${styles.tile} ${styles.add}`} style={{ left: x, top: y }} onClick={() => setAdding(true)}>
        <span className={`${styles.plus} sq`} aria-hidden="true">
          <Plus />
        </span>
        <span className={styles.label}>{t("links.add")}</span>
      </button>}
      {adding && <LinkDialog onClose={() => setAdding(false)} />}
    </>
  );
}
