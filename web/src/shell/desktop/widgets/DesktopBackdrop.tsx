import { LayoutGrid, Plus } from "@/design/icons";
import { useState } from "react";
import { ContextMenuArea } from "@/design";
import { t } from "@/i18n";
import { AddToDesk } from "../icons/AddToDesk";
import { AddPanel } from "./AddPanel";
import styles from "./Widgets.module.css";

/** The empty desktop between the wallpaper and everything on it: right-click or a long press adds a widget or puts apps on the desktop. */
export function DesktopBackdrop() {
  const [adding, setAdding] = useState<"panel" | "apps" | null>(null);
  const items = [
    { label: t("home.addWidget"), icon: <Plus />, onSelect: () => setAdding("panel") },
    { label: t("desktop.addIcons"), icon: <LayoutGrid />, onSelect: () => setAdding("apps") },
  ];
  return (
    <>
      <ContextMenuArea items={items}>
        <div className={styles.backdrop} />
      </ContextMenuArea>
      {adding === "panel" && <AddPanel onClose={() => setAdding(null)} />}
      {adding === "apps" && <AddToDesk onClose={() => setAdding(null)} />}
    </>
  );
}
