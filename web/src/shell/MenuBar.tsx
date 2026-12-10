import * as Bar from "@radix-ui/react-menubar";
import { Check, Wifi, WifiOff } from "lucide-react";
import { useSyncExternalStore } from "react";
import { type MessageKey, t } from "../i18n";
import { type AppDef, type MenuSpec, findApp } from "./apps";
import { Clock } from "./Clock";
import { commandState, runCommand } from "./context";
import { ControlCenter } from "./ControlCenter";
import { Logo } from "./Logo";
import type { Win } from "./windows";

type Props = {
  hostname: string;
  username: string;
  focusedApp: AppDef | undefined;
  focusedWindow: Win | undefined;
  onOpen: (id: string, arg?: string) => void;
  onWindowCommand: (command: string) => void;
  onSignOut: () => void;
};

const WINDOW_MENU: MenuSpec = {
  titleKey: "menu.window",
  items: [
    { labelKey: "window.minimize", command: "window.minimize" },
    { labelKey: "window.zoom", command: "window.zoom" },
    { separator: true },
    { labelKey: "window.left", command: "window.left", shortcut: "⌃⌥←" },
    { labelKey: "window.right", command: "window.right", shortcut: "⌃⌥→" },
    { labelKey: "window.fill", command: "window.fill", shortcut: "⌃⌥↑" },
    { labelKey: "window.restore", command: "window.restore", shortcut: "⌃⌥↓" },
    { separator: true },
    { labelKey: "window.mission", command: "mission", shortcut: "⌃↑" },
    { separator: true },
    { labelKey: "window.close", command: "window.close" },
  ],
};

function useOnline(): boolean {
  return useSyncExternalStore(
    (notify) => {
      window.addEventListener("online", notify);
      window.addEventListener("offline", notify);
      return () => {
        window.removeEventListener("online", notify);
        window.removeEventListener("offline", notify);
      };
    },
    () => navigator.onLine,
  );
}

function Panel({ children }: { children: React.ReactNode }) {
  return <div className="menu-panel sq sq-masked-shadow">{children}</div>;
}

function MenuContent({ children }: { children: React.ReactNode }) {
  return (
    <Bar.Portal>
      <Bar.Content className="menu sq-shadow" align="start" sideOffset={3} alignOffset={-4} collisionPadding={6}>
        <Panel>{children}</Panel>
      </Bar.Content>
    </Bar.Portal>
  );
}

function Item({
  label,
  shortcut,
  disabled,
  checked,
  onSelect,
}: {
  label: string;
  shortcut?: string;
  disabled?: boolean;
  checked?: boolean;
  onSelect: () => void;
}) {
  return (
    <Bar.Item className="menu-item" disabled={disabled} onSelect={onSelect}>
      <span className="menu-check">{checked && <Check aria-hidden="true" />}</span>
      <span className="menu-label">{label}</span>
      {shortcut && <kbd className="menu-shortcut">{shortcut}</kbd>}
    </Bar.Item>
  );
}

export function MenuBar({ hostname, username, focusedApp, focusedWindow, onOpen, onWindowCommand, onSignOut }: Props) {
  const online = useOnline();
  // With no window in front the desktop belongs to Files, like the Finder on a Mac.
  const app = focusedApp ?? findApp("files");
  const appName = app ? t(app.titleKey) : t("app.name");

  const renderSpec = (spec: MenuSpec, run: (command: string) => void, state: (command: string) => { disabled?: boolean; checked?: boolean }) => (
    <Bar.Menu key={spec.titleKey}>
      <Bar.Trigger className="menubar-item">{t(spec.titleKey)}</Bar.Trigger>
      <MenuContent>
        {spec.items.map((item, i) =>
          "separator" in item ? (
            <Bar.Separator key={`sep-${i}`} className="menu-sep" />
          ) : (
            <Item
              key={item.command}
              label={t(item.labelKey)}
              shortcut={item.shortcut}
              {...state(item.command)}
              onSelect={() => run(item.command)}
            />
          ),
        )}
      </MenuContent>
    </Bar.Menu>
  );

  const appMenus: MenuSpec[] = focusedWindow && app ? app.menus : [];
  const windowState = (command: string) => ({
    disabled:
      command !== "mission" &&
      (!focusedWindow ||
        (!app?.resizable && command !== "window.minimize" && command !== "window.close")),
  });

  return (
    <header className="menubar">
      <Bar.Root className="menubar-menus" loop>
        <Bar.Menu>
          <Bar.Trigger className="menubar-item menubar-logo" aria-label={t("menu.system")}>
            <Logo className="menubar-logo-mark" mono />
          </Bar.Trigger>
          <MenuContent>
            <Item label={t("menu.aboutServer")} onSelect={() => onOpen("about")} />
            <Bar.Separator className="menu-sep" />
            <Item label={t("menu.settings")} onSelect={() => onOpen("settings")} />
            <Item label={t("menu.store")} onSelect={() => onOpen("store")} />
            <Bar.Separator className="menu-sep" />
            <Item label={t("menu.restart")} disabled onSelect={() => {}} />
            <Item label={t("menu.shutDown")} disabled onSelect={() => {}} />
            <Bar.Separator className="menu-sep" />
            <Item label={t("menu.logOut", { name: username })} onSelect={onSignOut} />
          </MenuContent>
        </Bar.Menu>

        <Bar.Menu>
          <Bar.Trigger className="menubar-item menubar-app">{appName}</Bar.Trigger>
          <MenuContent>
            <Item label={t("menu.aboutApp", { app: appName })} onSelect={() => onOpen("about")} />
            <Bar.Separator className="menu-sep" />
            <Item label={t("menu.settings")} onSelect={() => onOpen("settings")} />
            <Bar.Separator className="menu-sep" />
            {focusedWindow ? (
              <Item label={t("menu.quitApp", { app: appName })} onSelect={() => onWindowCommand("window.close")} />
            ) : (
              <Item label={t("menu.newWindow")} onSelect={() => onOpen("files")} />
            )}
          </MenuContent>
        </Bar.Menu>

        {!focusedWindow &&
          renderSpec(
            { titleKey: "menu.file", items: [{ labelKey: "menu.newWindow", command: "new" }] },
            () => onOpen("files"),
            () => ({}),
          )}
        {app &&
          appMenus.map((spec) =>
            renderSpec(
              spec,
              (command) => runCommand(app.id, command),
              (command) => commandState(app.id, command),
            ),
          )}
        {renderSpec(WINDOW_MENU, onWindowCommand, windowState)}
        {renderSpec(
          { titleKey: "menu.help", items: [{ labelKey: "menu.helpAbout" as MessageKey, command: "about" }] },
          () => onOpen("about"),
          () => ({}),
        )}
      </Bar.Root>

      <div className="menubar-status">
        <span className="menubar-item menubar-icon" title={t(online ? "status.online" : "status.offline", { host: hostname || t("app.name") })}>
          {online ? <Wifi aria-hidden="true" /> : <WifiOff aria-hidden="true" />}
          <span className="sr-only">{t(online ? "status.online" : "status.offline", { host: hostname })}</span>
        </span>
        <ControlCenter hostname={hostname} />
        <span className="menubar-item menubar-clock">
          <Clock />
        </span>
      </div>
    </header>
  );
}
