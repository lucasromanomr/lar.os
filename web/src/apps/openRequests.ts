// Lets code outside the shell (a context menu, another app) ask the shell to open an app.
import { useEffect, useRef } from "react";

type Listener = (appId: string) => void;
const listeners = new Set<Listener>();

/** Asks every mounted shell to open (or bring forward) the app `appId`. */
export function requestOpenApp(appId: string): void {
  for (const listener of listeners) listener(appId);
}

/** Calls `open` whenever an app is requested; the shell mounts this once. */
export function useOpenAppRequests(open: (appId: string) => void): void {
  const latest = useRef(open);
  useEffect(() => {
    latest.current = open;
  });
  useEffect(() => {
    const listener: Listener = (appId) => latest.current(appId);
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);
}
