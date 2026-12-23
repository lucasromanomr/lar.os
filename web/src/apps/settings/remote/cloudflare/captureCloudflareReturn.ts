import type { CloudflareOAuthFinishBody } from "@/api/generated/CloudflareOAuthFinishBody";
import { parseConnectionResponse } from "./connectionResponse";

const RETURN_PATH = "/connect/cloudflare";
const MARKER = "cloudflareSignIn";

/** Flags the current history entry so returning from a separate page can reopen the paste step. */
export function markCloudflareSignIn(started: boolean): void {
  const { [MARKER]: previous, ...state } = (window.history.state ?? {}) as Record<string, unknown>;
  if (!started && !previous) return;
  window.history.replaceState(started ? { ...state, [MARKER]: true } : state, "");
}

/** Whether this history entry started a sign-in that can return through the clipboard. */
export function awaitingCloudflareResponse(): boolean {
  return window.history.state?.[MARKER] === true;
}

export type CapturedCloudflareReturn = { take: () => CloudflareOAuthFinishBody | null };

/** Removes the response from history before parsing it and makes it available for one submission. */
export function captureCloudflareReturn(page: Pick<Window, "location" | "history">): CapturedCloudflareReturn | null {
  const { location, history } = page;
  if (location.pathname !== RETURN_PATH && location.pathname !== `${RETURN_PATH}/`) return null;
  const fragment = location.hash;
  history.replaceState(null, "", "/");
  if (!fragment) return null;

  let response = parseConnectionResponse(fragment.slice(1));
  return {
    take: () => {
      const captured = response;
      response = null;
      return captured;
    },
  };
}
