// Mock of `/api/v1/account/passkeys`: one passkey made on the Mac and one on the Tailscale name.
import type { PasskeyDto } from "../generated/PasskeyDto";
import { json, type MockRoute, noContent } from "./respond";

const START: PasskeyDto[] = [
  { id: 1, name: "Safari on macOS", rpId: "localhost", backedUp: true, createdAt: "2026-12-11T03:10:00Z", lastUsedAt: "2026-12-11T03:40:00Z" },
  { id: 2, name: "Safari on iPhone", rpId: "laros.tail1234.ts.net", backedUp: true, createdAt: "2026-12-11T03:20:00Z", lastUsedAt: null },
];

let passkeys = START;

/** Test seam: back to the two starting passkeys. */
export function resetPasskeysMock(): void {
  passkeys = START;
}

/** Answers passkey list requests; list it before the account mock. Making one needs a real browser. */
export const passkeysMock: MockRoute = (method, url) => {
  const path = url.pathname;
  if (!path.startsWith("/api/v1/account/passkeys")) return undefined;
  if (path === "/api/v1/account/passkeys" && method === "GET") return json(200, passkeys);
  const id = Number(path.split("/").pop());
  if (method === "DELETE") {
    passkeys = passkeys.filter((p) => p.id !== id);
    return noContent();
  }
  return json(400, { error: "mock", code: "passkeys_need_https" });
};
