// Mock of two-factor: the signed-in user starts with it off; Ana (user 2) has it on. The right
// code is always 123456 and the password "secret-pass". Signing in with the password
// "twofactor" asks for a code.
import type { TwoFactorStatusDto } from "../generated/TwoFactorStatusDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const CODES = ["k7m2p-x9qrt", "h3vwz-a8c4n", "p2dfk-7ymue", "b9tgs-r4hxq", "w6npj-3kzva", "c8eqm-5tbyf", "s4hux-m2wkd", "y7arp-9cdnz", "f3jvk-6qhtm", "n5zbw-8xrge"];
const GOOD = "123456";
const PASSWORD = "secret-pass";

let mine: TwoFactorStatusDto = { enabled: false, recoveryCodesLeft: 0 };
let others = [2];

/** Test seam: two-factor off for the signed-in user, on for Ana. */
export function resetTwoFactorMock(): void {
  mine = { enabled: false, recoveryCodesLeft: 0 };
  others = [2];
}

const wrongPassword = () => failure(400, "account_wrong_password", "the current password is wrong");

function own(method: string, path: string, body: { password?: string; code?: string }): Response | undefined {
  const action = path.slice("/api/v1/account/two-factor".length);
  if (action === "" && method === "GET") return json(200, mine);
  if (method !== "POST") return undefined;
  if (action === "/confirm") {
    if (body.code?.replace(/\s/g, "") !== GOOD) return failure(400, "two_factor_wrong_code", "the code is wrong");
    mine = { enabled: true, recoveryCodesLeft: CODES.length };
    return json(200, { recoveryCodes: CODES });
  }
  if (body.password !== PASSWORD) return wrongPassword();
  if (action === "/setup") return json(200, { secret: "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP", uri: "otpauth://totp/LarOS:lucas?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=LarOS&algorithm=SHA1&digits=6&period=30" });
  if (action === "/off") {
    mine = { enabled: false, recoveryCodesLeft: 0 };
    return noContent();
  }
  if (action === "/recovery-codes") {
    mine = { ...mine, recoveryCodesLeft: CODES.length };
    return json(200, { recoveryCodes: CODES });
  }
  return undefined;
}

/** Answers `/api/v1/account/two-factor` and `/api/v1/two-factor`; list it before the account mock. */
export const twoFactorMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path.startsWith("/api/v1/account/two-factor")) return own(method, path, (body ?? {}) as { password?: string; code?: string });
  if (path === "/api/v1/two-factor/users") return json(200, { userIds: mine.enabled ? [1, ...others] : others });
  const reset = /^\/api\/v1\/two-factor\/users\/(\d+)$/.exec(path);
  if (reset && method === "DELETE") {
    others = others.filter((id) => id !== Number(reset[1]));
    return noContent();
  }
  return undefined;
};

/** The code step of sign-in: `onSignedIn` runs when the code is right. */
export function secondFactorMock(body: unknown, onSignedIn: () => void): Response {
  const { code } = body as { code: string };
  if (code.replace(/\s/g, "") !== GOOD && !CODES.includes(code.toLowerCase())) {
    return failure(400, "two_factor_wrong_code", "the code is wrong");
  }
  onSignedIn();
  return json(200, { username: "lucas", role: "admin" });
}
