// A setting kept on this device only (font, density): a fixed list of values, the first one
// the default, stored in localStorage and shown as an attribute on <html> for the CSS tokens.
import { useSyncExternalStore } from "react";

/** One device-local choice and the helpers around it. */
export type DeviceChoice<T extends string> = {
  /** Reads a stored value; anything unknown is the default. */
  parse: (raw: string | null | undefined) => T;
  /** Writes the attribute on `root`; the default writes none. */
  apply: (root: HTMLElement, value: T) => void;
  current: () => T;
  set: (value: T) => void;
  /** Applies the stored value before the first paint. */
  init: () => void;
  /** The value and its setter, re-rendering when it changes anywhere. */
  use: () => [T, (value: T) => void];
};

/**
 * Builds a device-local choice stored under `key` and written to `data-<attribute>` on <html>.
 * `values[0]` is the default.
 */
export function deviceChoice<T extends string>(key: string, attribute: string, values: readonly [T, ...T[]]): DeviceChoice<T> {
  const fallback = values[0];
  const listeners = new Set<() => void>();
  const parse = (raw: string | null | undefined): T => values.find((v) => v === raw) ?? fallback;
  const read = (): T => {
    try {
      return parse(globalThis.localStorage?.getItem(key));
    } catch {
      return fallback;
    }
  };
  let value = read();
  const apply = (root: HTMLElement, next: T) => {
    if (next === fallback) delete root.dataset[attribute];
    else root.dataset[attribute] = next;
  };
  const current = () => value;
  const set = (next: T) => {
    value = next;
    try {
      if (next === fallback) globalThis.localStorage?.removeItem(key);
      else globalThis.localStorage?.setItem(key, next);
    } catch {
      // The choice still applies for this visit.
    }
    apply(document.documentElement, next);
    for (const listener of listeners) listener();
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  };
  return {
    parse,
    apply,
    current,
    set,
    init: () => apply(document.documentElement, value),
    use: () => [useSyncExternalStore(subscribe, current, current), set],
  };
}
