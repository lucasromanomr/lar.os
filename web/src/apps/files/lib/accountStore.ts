import { currentUsername } from "@/auth/currentUser";

/** A Files preference or history snapshot shared by windows for the same account on this device. */
export function accountStore<T>(name: string, parse: (raw: string | null) => T, legacyDefaults?: string) {
  const listeners = new Set<() => void>();
  let key: string | undefined;
  let value: T;

  // Auth changes remount the desktop. Resolve the username lazily, after sign-in.
  function read(): T {
    const next = `${name}:${currentUsername() ?? ""}`;
    if (key !== next) {
      key = next;
      try {
        const storage = globalThis.localStorage;
        value = parse(storage?.getItem(key) ?? (legacyDefaults && storage?.getItem(legacyDefaults)) ?? null);
      } catch {
        value = parse(null);
      }
    }
    return value;
  }

  function subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
  }

  const notify = () => listeners.forEach((listener) => listener());
  globalThis.addEventListener?.("storage", (event) => {
    if (event.key === key || event.key === null) {
      key = undefined;
      notify();
    }
  });

  function update(change: (previous: T) => T) {
    value = change(read());
    try {
      if (key) globalThis.localStorage?.setItem(key, JSON.stringify(value));
    } catch {
      // Storage is blocked or full. Keep this visit's choices in memory.
    }
    notify();
  }

  return { read, subscribe, update };
}
