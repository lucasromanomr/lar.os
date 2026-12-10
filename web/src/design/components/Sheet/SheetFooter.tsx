import { type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";
import { Button } from "../Button/Button";
import { SheetPageContext, useSheet } from "./context";
import styles from "./Sheet.module.css";

export type SheetFooterProps = {
  /** Notes, errors or secondary actions on the left. */
  start?: ReactNode;
  /** The actions on the right; put the default one last. */
  children?: ReactNode;
  /** Label of a button that closes the sheet, shown before the actions ("Cancel", "Close"). */
  cancel?: string;
};

/**
 * The bottom bar of the sheet around it, so the actions stay in reach while the body scrolls.
 * Outside a sheet it is a plain row. Only the page on screen (see `SheetPage`) shows its footer.
 */
export function SheetFooter({ start, children, cancel }: SheetFooterProps) {
  const sheet = useSheet();
  const visible = useContext(SheetPageContext);
  if (!visible) return null;
  const bar = (
    <div className={styles.footerRow}>
      {start && <div className={styles.footerStart}>{start}</div>}
      <div className={styles.footerEnd}>
        {cancel && sheet && (
          <Button variant="plain" onClick={sheet.close}>
            {cancel}
          </Button>
        )}
        {children}
      </div>
    </div>
  );
  if (!sheet) return bar;
  return sheet.footer ? createPortal(bar, sheet.footer) : null;
}

/** One page of a sheet with sections: stays mounted (drafts survive) but shows only when `active`. */
export function SheetPage({ active, children }: { active: boolean; children: ReactNode }) {
  return (
    <SheetPageContext.Provider value={active}>
      <div className={active ? `${styles.page} enter` : styles.page} hidden={!active}>
        {children}
      </div>
    </SheetPageContext.Provider>
  );
}
