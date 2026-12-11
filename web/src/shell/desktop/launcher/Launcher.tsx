import { CircleMinus, ExternalLink, EyeOff, LayoutGrid, PanelBottom } from "@/design/icons";
import { Dialog } from "radix-ui";
import { type CSSProperties, useState } from "react";
import { ContextMenuArea, type MenuItem, SearchField } from "@/design";
import { t } from "@/i18n";
import { useKept } from "../dock/dockStore";
import { onDesk, setOnDesk, useDesk } from "../icons/deskStore";
import { filterApps } from "./filterApps";
import styles from "./Launcher.module.css";
import { useCarryToDock } from "./useCarryToDock";
import { type LauncherEntry, useLauncherEntries } from "./useLauncherEntries";

type Props = { onOpen: (id: string) => void; onClose: () => void };

/**
 * Full-screen grid of every app (system, installed and links, on the desk or not) with a search field, over a blurred desktop. A modal dialog:
 * focus stays inside until it closes and then returns to what opened it. The dialog itself
 * focuses the search field (its first control) with a mouse or keyboard; `autoFocus` there would
 * hide the opener from it.
 */
export function Launcher({ onOpen, onClose }: Props) {
  const [query, setQuery] = useState("");
  // Radix returns focus only to a Dialog.Trigger, and the launcher opens from several places.
  const [opener] = useState(() => document.activeElement);
  const dock = useKept();
  const desk = useDesk();
  const carry = useCarryToDock(onClose);
  const entries = useLauncherEntries(72);
  const carried = carry.carry ? entries.find((entry) => entry.id === carry.carry?.id) : undefined;
  const apps = filterApps(entries, query, (entry) => entry.title);
  // A system app opens through the shell; an installed app or a link opens its own page.
  const launch = (entry: LauncherEntry) => {
    if (!entry.open) return onOpen(entry.id);
    entry.open();
    onClose();
  };
  const menu = (entry: LauncherEntry): MenuItem[] => {
    const openItem = { label: t("dock.open"), icon: <ExternalLink />, onSelect: () => launch(entry) };
    if (entry.link) return [openItem];
    return [
      openItem,
      dock.kept.includes(entry.id)
        ? { label: t("home.removeFromDock"), icon: <CircleMinus />, onSelect: () => dock.toggle(entry.id) }
        : { label: t("dock.keep"), icon: <PanelBottom />, onSelect: () => dock.toggle(entry.id) },
      onDesk(desk, entry.id)
        ? { label: t("desktop.removeIcon"), icon: <EyeOff />, onSelect: () => setOnDesk(entry.id, false) }
        : { label: t("desktop.showOnDesk"), icon: <LayoutGrid />, onSelect: () => setOnDesk(entry.id, true) },
    ];
  };
  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Content
          className={styles.launcher}
          data-carrying={carry.carry ? "" : undefined}
          aria-describedby={undefined}
          onOpenAutoFocus={(event) => {
            // On touch, focusing the search field would raise the keyboard over the grid the
            // user came to see: the dialog itself takes focus, the field waits for a tap.
            if (!window.matchMedia("(pointer: coarse)").matches) return;
            event.preventDefault();
            if (event.currentTarget instanceof HTMLElement) event.currentTarget.focus();
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            // Only when focus has nowhere else to be: an app opened from here focuses its window.
            const lost = document.activeElement === null || document.activeElement === document.body;
            if (lost && opener instanceof HTMLElement) opener.focus();
          }}
          onClick={(event) => event.target === event.currentTarget && onClose()}
          onKeyDown={(event) => {
            // Enter in the search field opens the first match; a focused app button opens its own.
            if (event.key === "Enter" && event.target instanceof HTMLInputElement && apps[0]) launch(apps[0]);
          }}
        >
          <Dialog.Title className="sr-only">{t("shell.launcher")}</Dialog.Title>
          <SearchField
            className={styles.search}
            value={query}
            onChange={setQuery}
            placeholder={t("shell.searchApps")}
            clearLabel={t("common.clear")}
          />
          <ul className={styles.grid}>
            {apps.map((app, index) => (
              <li key={app.id} className="enter-stagger" style={{ "--i": index } as CSSProperties}>
                <ContextMenuArea items={menu(app)}>
                  <button
                    type="button"
                    className={styles.app}
                    onPointerDown={app.link ? undefined : carry.begin(app.id)}
                    onClick={() => !carry.dragged() && launch(app)}
                  >
                    {app.picture}
                    <span>{app.title}</span>
                  </button>
                </ContextMenuArea>
              </li>
            ))}
          </ul>
          {apps.length === 0 && <p className={styles.empty}>{t("shell.noApps")}</p>}
          {carry.carry && carried && (
            <div className={styles.carried} style={{ left: carry.carry.x, top: carry.carry.y }} aria-hidden="true">
              {carried.picture}
            </div>
          )}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
