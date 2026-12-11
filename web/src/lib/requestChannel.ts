// A one-shot request from one part of the UI to another that may not be mounted yet: the
// global search asks the Store to show an app, then asks the shell to open the Store.
import { useEffect, useRef } from "react";

/** Sends requests and lets one mounted component take them. */
export type RequestChannel<T> = {
  /** Leaves `value` for the receiver; a newer request replaces one not taken yet. */
  send: (value: T) => void;
  /**
   * Calls `onRequest` with a request left before the component mounted and with every later
   * one. Each request is taken once, so reopening the receiver later does not replay it.
   */
  useRequests: (onRequest: (value: T) => void) => void;
};

/** A new channel; keep it at module level next to its receiver. */
export function requestChannel<T>(): RequestChannel<T> {
  let pending: { value: T } | null = null;
  const listeners = new Set<() => void>();
  return {
    send(value) {
      pending = { value };
      for (const listener of listeners) listener();
    },
    useRequests(onRequest) {
      const latest = useRef(onRequest);
      useEffect(() => {
        latest.current = onRequest;
      });
      useEffect(() => {
        const take = () => {
          if (!pending) return;
          const { value } = pending;
          pending = null;
          latest.current(value);
        };
        take();
        listeners.add(take);
        return () => {
          listeners.delete(take);
        };
      }, []);
    },
  };
}
