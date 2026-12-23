import { useCallback, useEffect, useRef, useState } from "react";
import { cloudflareApi } from "@/api/remoteAccess";
import type { Phase } from "@/auth/useAuthPhase";
import { t } from "@/i18n";
import { awaitingCloudflareResponse, markCloudflareSignIn, type CapturedCloudflareReturn } from "./captureCloudflareReturn";
import { connectionError, expiredConnection, type ConnectionResult } from "./connectionResult";

/** Finishes a captured response once, and only in the original authenticated session. */
export function useCloudflareReturn(captured: CapturedCloudflareReturn | null, phase: Phase["kind"]) {
  const [result, setResult] = useState<ConnectionResult | null>(() => !captured && awaitingCloudflareResponse() ? { kind: "paste" } : null);
  const pending = useRef<Promise<ConnectionResult> | null>(null);
  const consumed = useRef(false);

  useEffect(() => {
    if (phase === "signin" || phase === "setup") {
      if (awaitingCloudflareResponse() || (captured && !consumed.current)) {
        markCloudflareSignIn(false);
        captured?.take();
        consumed.current = true;
        setResult(expiredConnection());
      }
      return;
    }
    if (phase !== "ready" || !captured || consumed.current) return;
    if (!pending.current) {
      const response = captured.take();
      pending.current = response
        ? cloudflareApi.finishOAuth(response).catch((error: unknown) => connectionError(error, "oauth"))
        : Promise.resolve({ kind: "error", text: t("cloudflareConnect.invalidResponse") });
    }
    // StrictMode can replace the listener while the same request is in flight.
    let active = true;
    void pending.current.then((next) => {
      if (!active) return;
      pending.current = null;
      consumed.current = true;
      setResult(next);
    });
    return () => { active = false; };
  }, [captured, phase]);

  const dismiss = useCallback(() => setResult(null), []);
  const expire = useCallback(() => setResult(expiredConnection()), []);
  return { result, dismiss, expire };
}
