// What an app can ask of the window (desktop) or full-screen page (handheld) it lives in.

import { type PointerEvent, createContext, useContext, useEffect, useRef } from "react";

export type ShellMode = "desktop" | "handheld";

export type WindowApi = {
  mode: ShellMode;
  /** The window has keyboard focus (always true on handheld). */
  focused: boolean;
  /** Starts moving the window; call from pointerdown on a toolbar background. */
  beginDrag: (event: PointerEvent<HTMLElement>) => void;
  /** Green button / double-click on the title: fill the screen or go back. */
  toggleZoom: () => void;
  /** Title shown in the handheld nav bar and in Mission Control (defaults to the app name). */
  setTitle: (title: string | null) => void;
  /** Handheld back button: a handler takes over (e.g. go to the parent folder); null goes home. */
  setBack: (back: { label: string; run: () => void } | null) => void;
  /** Opens another app, optionally with an argument (e.g. Files at a folder). */
  openApp: (id: string, arg?: string) => void;
  /** Ends the session and goes back to the sign-in screen. */
  signOut: () => void;
  /** Argument the app was opened with, if any; changes each time it is opened with one. */
  arg: { value: string; n: number } | null;
};

const noop = () => {};

export const WindowContext = createContext<WindowApi>({
  mode: "desktop",
  focused: true,
  beginDrag: noop,
  toggleZoom: noop,
  setTitle: noop,
  setBack: noop,
  openApp: noop,
  signOut: noop,
  arg: null,
});

export function useWindow(): WindowApi {
  return useContext(WindowContext);
}

/** State of a menu command, asked when its menu opens. */
export type CommandState = { disabled?: boolean; checked?: boolean };
export type CommandHandler = {
  run: (command: string) => void;
  state?: (command: string) => CommandState;
};

// One window per app, so commands are routed by app id.
const handlers = new Map<string, CommandHandler>();

export function runCommand(appId: string, command: string): boolean {
  const handler = handlers.get(appId);
  if (!handler) return false;
  handler.run(command);
  return true;
}

export function commandState(appId: string, command: string): CommandState {
  return handlers.get(appId)?.state?.(command) ?? {};
}

/** Lets the menu bar reach the app's commands while it is mounted. */
export function useCommands(appId: string, handler: CommandHandler): void {
  const ref = useRef(handler);
  ref.current = handler;
  useEffect(() => {
    const proxy: CommandHandler = {
      run: (c) => ref.current.run(c),
      state: (c) => ref.current.state?.(c) ?? {},
    };
    handlers.set(appId, proxy);
    return () => {
      if (handlers.get(appId) === proxy) handlers.delete(appId);
    };
  }, [appId]);
}
