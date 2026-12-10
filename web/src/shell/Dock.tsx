import * as Ctx from "@radix-ui/react-context-menu";
import { Check } from "lucide-react";
import { type PointerEvent, type ReactNode, useState } from "react";
import { t } from "../i18n";
import { settings, useSettings } from "../settings/store";
import { type AppDef, AppIcon, findApp } from "./apps";
import { TrashIcon } from "./icons";
import { magnify, restingCenters } from "./magnify";
import type { Win } from "./windows";

type Props = {
  apps: AppDef[];
  windows: Win[];
  focusedId: string | undefined;
  /** App currently launching (bounces once). */
  launching: string | null;
  onActivate: (id: string) => void;
  onOpen: (id: string, arg?: string) => void;
  onQuit: (id: string) => void;
  onRestore: (id: string) => void;
};

const ICON = 52;
const GAP = 7;
const SEPARATOR = 13;
const PADDING = 6;

type Slot =
  | { kind: "app"; app: AppDef; pinned: boolean }
  | { kind: "separator"; key: string }
  | { kind: "minimized"; win: Win; app: AppDef }
  | { kind: "trash" };

function slotWidth(slot: Slot): number {
  return slot.kind === "separator" ? SEPARATOR : ICON;
}

function DockMenu({ children, items }: { children: ReactNode; items: ReactNode }) {
  return (
    <Ctx.Root>
      <Ctx.Trigger asChild>{children}</Ctx.Trigger>
      <Ctx.Portal>
        <Ctx.Content className="menu sq-shadow" collisionPadding={8}>
          <div className="menu-panel sq sq-masked-shadow">{items}</div>
        </Ctx.Content>
      </Ctx.Portal>
    </Ctx.Root>
  );
}

function MenuItem({ label, onSelect, checked }: { label: string; onSelect: () => void; checked?: boolean }) {
  return (
    <Ctx.Item className="menu-item" onSelect={onSelect}>
      <span className="menu-check">{checked && <Check aria-hidden="true" />}</span>
      <span className="menu-label">{label}</span>
    </Ctx.Item>
  );
}

export function Dock({ apps, windows, focusedId, launching, onActivate, onOpen, onQuit, onRestore }: Props) {
  const { dockApps, dockMagnification } = useSettings();
  const [pointer, setPointer] = useState<number | null>(null);

  const pinned = dockApps.map(findApp).filter((a): a is AppDef => a !== undefined);
  const running = apps.filter((a) => !dockApps.includes(a.id) && windows.some((w) => w.id === a.id));
  const minimized = windows.filter((w) => w.minimized);

  const slots: Slot[] = [
    ...pinned.map((app): Slot => ({ kind: "app", app, pinned: true })),
    ...running.map((app): Slot => ({ kind: "app", app, pinned: false })),
    { kind: "separator", key: "sep" },
    ...minimized.flatMap((win): Slot[] => {
      const app = findApp(win.id);
      return app ? [{ kind: "minimized", win, app }] : [];
    }),
    { kind: "trash" },
  ];

  const widths = slots.map(slotWidth);
  const centers = restingCenters(widths, GAP);
  const restingWidth = widths.reduce((a, b) => a + b, 0) + GAP * (widths.length - 1) + PADDING * 2;
  const scales = magnify(centers, dockMagnification ? pointer : null);

  const onMove = (event: PointerEvent<HTMLElement>) => {
    if (event.pointerType !== "mouse") return;
    const restingLeft = window.innerWidth / 2 - restingWidth / 2 + PADDING;
    setPointer(event.clientX - restingLeft);
  };

  const togglePin = (id: string) => {
    const next = dockApps.includes(id) ? dockApps.filter((a) => a !== id) : [...dockApps, id];
    settings.update({ dockApps: next });
  };

  const render = (slot: Slot, i: number) => {
    const scale = scales[i] ?? 1;
    const size = slotWidth(slot) * (slot.kind === "separator" ? 1 : scale);
    const style = { width: size, "--size": `${ICON * scale}px` } as React.CSSProperties;

    if (slot.kind === "separator") return <li key={slot.key} className="dock-separator" aria-hidden="true" style={style} />;

    if (slot.kind === "trash") {
      return (
        <li key="trash" className="dock-slot" style={style}>
          <button type="button" className="dock-item" aria-label={t("files.place.trash")} onClick={() => onOpen("files", "@trash")}>
            <span className="app-icon dock-icon">
              <TrashIcon />
            </span>
            <span className="dock-tip">{t("files.place.trash")}</span>
          </button>
        </li>
      );
    }

    if (slot.kind === "minimized") {
      return (
        <li key={`min-${slot.win.id}`} className="dock-slot" style={style}>
          <button
            type="button"
            className="dock-item dock-minimized"
            aria-label={t("dock.restore", { app: t(slot.app.titleKey) })}
            onClick={() => onRestore(slot.win.id)}
          >
            <span className="dock-thumb sq">
              <span className="dock-thumb-bar" />
              <AppIcon app={slot.app} className="dock-thumb-badge" />
            </span>
            <span className="dock-tip">{t(slot.app.titleKey)}</span>
          </button>
        </li>
      );
    }

    const { app } = slot;
    const win = windows.find((w) => w.id === app.id);
    const open = win !== undefined;
    return (
      <li key={app.id} className="dock-slot" style={style}>
        <DockMenu
          items={
            <>
              <MenuItem label={t(open ? "dock.show" : "dock.open")} onSelect={() => onOpen(app.id)} />
              <Ctx.Separator className="menu-sep" />
              <MenuItem label={t("dock.keep")} checked={slot.pinned} onSelect={() => togglePin(app.id)} />
              {open && (
                <>
                  <Ctx.Separator className="menu-sep" />
                  <MenuItem label={t("dock.quit")} onSelect={() => onQuit(app.id)} />
                </>
              )}
            </>
          }
        >
          <button
            type="button"
            className={`dock-item${open ? " is-open" : ""}${launching === app.id ? " is-launching" : ""}${focusedId === app.id ? " is-front" : ""}`}
            aria-label={t(app.titleKey)}
            aria-pressed={open && !win.minimized}
            data-dock-app={app.id}
            onClick={() => onActivate(app.id)}
          >
            <AppIcon app={app} className="dock-icon" />
            <span className="dock-tip">{t(app.titleKey)}</span>
          </button>
        </DockMenu>
      </li>
    );
  };

  return (
    <div className="dock-wrap">
      <nav
        className={`dock sq-shadow${pointer !== null && dockMagnification ? " is-magnifying" : ""}`}
        aria-label={t("shell.dock")}
        onPointerMove={onMove}
        onPointerLeave={() => setPointer(null)}
      >
        <div className="dock-plate sq sq-masked-shadow" aria-hidden="true" />
        <ul className="dock-items">{slots.map(render)}</ul>
      </nav>
    </div>
  );
}
