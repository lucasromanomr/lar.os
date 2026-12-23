import { useRef, useState } from "react";
import type { CloudflareCredentialDto } from "@/api/generated/CloudflareCredentialDto";
import type { ConnectTunnelBody } from "@/api/generated/ConnectTunnelBody";
import type { ConnectTunnelDto } from "@/api/generated/ConnectTunnelDto";
import type { TunnelDto } from "@/api/generated/TunnelDto";
import { cloudflareApi } from "@/api/remoteAccess";
import { t } from "@/i18n";
import { markCloudflareSignIn } from "./captureCloudflareReturn";
import { connectCredential } from "./cloudflareCredentialError";
import { parseConnectionResponse, signInUrl } from "./connectionResponse";
import { connectionError, type ConnectionNotice, type ConnectionResult } from "./connectionResult";

type Choice = Extract<ConnectTunnelDto, { kind: "chooseAccount" | "chooseTunnel" }>;
type Initial = Exclude<ConnectionResult, { kind: "connected" }> | null;

/** Runs one mutation at a time and keeps a selected account across tunnel discovery. */
export function useCloudflareConnection(initial: Initial, saved: CloudflareCredentialDto, onDone: (tunnel: TunnelDto) => void, onExpired: () => void) {
  const [choice, setChoice] = useState<Choice | null>(
    initial?.kind === "chooseAccount" || initial?.kind === "chooseTunnel" ? initial : null,
  );
  const [notice, setNotice] = useState<ConnectionNotice | null>(
    initial?.kind === "error" || initial?.kind === "expired" || initial?.kind === "cancelled" ? initial : null,
  );
  const [paste, setPaste] = useState(initial?.kind === "paste");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const account = useRef<string | undefined>(undefined);
  // Choices supplied on return from a redirect already belong to the account sign-in.
  const credential = useRef<CloudflareCredentialDto | null>(choice ? "oauth" : null);

  const accept = (result: ConnectTunnelDto) => {
    if (result.kind === "connected") onDone(result.tunnel);
    else setChoice(result);
  };

  const run = async (source: CloudflareCredentialDto, operation: () => Promise<void>) => {
    if (running.current) return false;
    running.current = true;
    setBusy(true);
    setNotice(null);
    try {
      await operation();
      return true;
    } catch (error) {
      const reason = connectionError(error, source);
      if (reason.kind === "expired") onExpired();
      else setNotice(reason);
      return false;
    } finally {
      running.current = false;
      setBusy(false);
    }
  };

  const connect = (body: ConnectTunnelBody) => {
    const source = connectCredential(body.apiToken, credential.current ?? saved);
    return run(source, async () => {
      const selected = body.accountId ?? account.current;
      const result = await cloudflareApi.connect({ ...(selected && { accountId: selected }), ...body });
      account.current = selected;
      credential.current = source;
      markCloudflareSignIn(false);
      accept(result);
    });
  };

  const start = () => run("oauth", async () => {
    const result = await cloudflareApi.startOAuth({ returnTo: window.location.origin });
    const url = signInUrl(result.authorizationUrl);
    if (!url) {
      setNotice({ kind: "error", text: t("cloudflareConnect.invalidDestination") });
      return;
    }
    markCloudflareSignIn(true);
    setPaste(true);
    window.location.assign(url.href);
  });

  const finish = (text: string) => {
    const response = parseConnectionResponse(text);
    if (!response) {
      setNotice({ kind: "error", text: t("cloudflareConnect.invalidResponse") });
      return Promise.resolve(false);
    }
    markCloudflareSignIn(false);
    setPaste(false);
    return run("oauth", async () => {
      const result = await cloudflareApi.finishOAuth(response);
      credential.current = "oauth";
      accept(result);
    });
  };

  return { choice, notice, paste, busy, connect, start, finish, clearNotice: () => setNotice(null) };
}
