import { createContext } from "react";
import { ApiError } from "@/api/client";
import { apiErrorText } from "@/api/errorKey";
import type { CloudflareCredentialDto } from "@/api/generated/CloudflareCredentialDto";
import type { ConnectTunnelDto } from "@/api/generated/ConnectTunnelDto";
import { t } from "@/i18n";
import { cloudflareCredentialErrorKey } from "./cloudflareCredentialError";

export type ConnectionNotice = { kind: "cancelled" | "error" | "expired"; text: string };
export type ConnectionResult = ConnectTunnelDto | ConnectionNotice | { kind: "paste" };

export const CloudflareReturnContext = createContext<{
  result: ConnectionResult | null;
  dismiss: () => void;
  expire: () => void;
}>({ result: null, dismiss: () => {}, expire: () => {} });

/** Maps sign-in cancellation and session loss to recovery messages without displaying provider text. */
export function connectionError(error: unknown, credential: CloudflareCredentialDto): ConnectionNotice {
  if (error instanceof ApiError) {
    if (error.status === 401) return expiredConnection();
    if (error.code === "cloudflare_oauth_denied") return { kind: "cancelled", text: t("cloudflareConnect.cancelled") };
    const key = cloudflareCredentialErrorKey(error.code, credential);
    if (key) return { kind: "error", text: t(key) };
  }
  return { kind: "error", text: apiErrorText(error, {}, "cloudflareConnect.failed") };
}

/** Prompts a signed-in user to start a fresh Cloudflare attempt. */
export function expiredConnection(): ConnectionNotice {
  return { kind: "expired", text: t("cloudflareConnect.expiredSession") };
}
