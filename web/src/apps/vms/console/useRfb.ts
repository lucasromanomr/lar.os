import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import type RFB from "@novnc/novnc";
import { consoleUrl } from "./consoleUrl";

/** Where the connection to a machine's screen stands. */
export type ConsoleStatus = "connecting" | "connected" | "closed" | "failed";

/** The screen's connection and what can be sent to it. */
export type RfbModel = {
  status: ConsoleStatus;
  /** Sends Ctrl+Alt+Del, which the browser would otherwise keep for itself. */
  ctrlAltDel: () => void;
};

/** noVNC is loaded only when a screen opens, so it stays out of the main bundle. */
const loadRfb = () => import("@novnc/novnc").then((m) => m.default);

/**
 * Connects noVNC to the machine `name`, drawing into `target`. The picture scales to fit
 * the element; leaving disconnects. To reconnect, mount the caller again (a new `key`).
 */
export function useRfb(target: RefObject<HTMLElement | null>, name: string): RfbModel {
  const rfb = useRef<RFB | null>(null);
  const [status, setStatus] = useState<ConsoleStatus>("connecting");
  useEffect(() => {
    let live = true;
    void loadRfb()
      .then((Rfb) => {
        const el = target.current;
        if (!live || !el) return;
        const client = new Rfb(el, consoleUrl(location, name), { wsProtocols: ["binary"], shared: true });
        client.scaleViewport = true;
        client.background = "transparent";
        client.addEventListener("connect", () => live && setStatus("connected"));
        client.addEventListener("disconnect", (e) => {
          if (!live) return;
          const clean = (e as CustomEvent<{ clean?: boolean }>).detail?.clean === true;
          setStatus(clean ? "closed" : "failed");
        });
        rfb.current = client;
      })
      .catch(() => live && setStatus("failed"));
    return () => {
      live = false;
      rfb.current?.disconnect();
      rfb.current = null;
    };
  }, [target, name]);
  const ctrlAltDel = useCallback(() => rfb.current?.sendCtrlAltDel(), []);
  return { status, ctrlAltDel };
}
