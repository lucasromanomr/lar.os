import { CircleMinus, ExternalLink, EyeOff, LayoutGrid, PanelBottom } from "@/design/icons";
import { Dialog } from "radix-ui";
import { type CSSProperties, useState } from "react";
import { visibleApps } from "@/apps/registry";
import { AppIcon, ContextMenuArea, SearchField } from "@/design";
import { t } from "@/i18n";
import { useKept } from "../dock/dockStore";
import { onDesk, setOnDesk, useDesk } from "../icons/deskStore";
import { filterApps } from "./filterApps";
import styles from "./Launcher.module.css";
import { useCarryToDock } from "./useCarryToDock";

type Props = { onOpen: (id: string) => void; onClose: () => void };

/**
 * Full-screen grid of every app with a search field, over a blurred desktop. A modal dialog:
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
  const carried = carry.carry ? visibleApps().find((app) => app.id === carry.carry?.id) : undefined;
  const apps = filterApps(visibleApps(), query, (app) => t(app.titleKey));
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
            if (event.key === "Enter" && event.target instanceof HTMLInputElement && apps[0]) onOpen(apps[0].id);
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
                <ContextMenuArea
                  items={[
                    { label: t("dock.open"), icon: <ExternalLink />, onSelect: () => onOpen(app.id) },
                    dock.kept.includes(app.id)
                      ? { label: t("home.removeFromDock"), icon: <CircleMinus />, onSelect: () => dock.toggle(app.id) }
                      : { label: t("dock.keep"), icon: <PanelBottom />, onSelect: () => dock.toggle(app.id) },
                    onDesk(desk, app.id)
                      ? { label: t("desktop.removeIcon"), icon: <EyeOff />, onSelect: () => setOnDesk(app.id, false) }
                      : { label: t("desktop.showOnDesk"), icon: <LayoutGrid />, onSelect: () => setOnDesk(app.id, true) },
                  ]}
                >
                  <button
                    type="button"
                    className={styles.app}
                    onPointerDown={carry.begin(app.id)}
                    onClick={() => !carry.dragged() && onOpen(app.id)}
                  >
                    <AppIcon icon={app.icon} tone={app.tone} size={72} />
                    <span>{t(app.titleKey)}</span>
                  </button>
                </ContextMenuArea>
              </li>
            ))}
          </ul>
          {apps.length === 0 && <p className={styles.empty}>{t("shell.noApps")}</p>}
          {carry.carry && carried && (
            <div className={styles.carried} style={{ left: carry.carry.x, top: carry.carry.y }} aria-hidden="true">
              <AppIcon icon={carried.icon} tone={carried.tone} size={64} />
            </div>
          )}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
