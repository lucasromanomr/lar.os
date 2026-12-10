import { Plus } from "@/design/icons";
import { useState } from "react";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { AddPanel } from "./AddPanel";
import styles from "./Widgets.module.css";

/** The empty desktop between the wallpaper and everything on it: right-click or a long press adds a widget. */
export function DesktopBackdrop() {
  const [adding, setAdding] = useState(false);
  return (
    <>
      <ContextMenuArea items={[{ label: t("home.addWidget"), icon: <Plus />, onSelect: () => setAdding(true) }]}>
        <div className={styles.backdrop} />
      </ContextMenuArea>
      {adding && <AddPanel onClose={() => setAdding(false)} />}
    </>
  );
}
