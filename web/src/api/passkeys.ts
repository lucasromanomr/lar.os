// Passkeys: one's own list under `/api/v1/account/passkeys`, sign-in under `/api/v1/auth/passkey`.
// Binary WebAuthn fields are base64url strings (see `auth/passkeyCeremony.ts`).
import type { AuthUser } from "./contracts";
import { request } from "./client";
import type { PasskeyDto } from "./generated/PasskeyDto";
import type { PasskeySignInDto } from "./generated/PasskeySignInDto";
import type { PasskeySignInOptionsDto } from "./generated/PasskeySignInOptionsDto";
import type { RegisterPasskeyDto } from "./generated/RegisterPasskeyDto";
import type { RegistrationOptionsDto } from "./generated/RegistrationOptionsDto";

const OWN = "/v1/account/passkeys";

/** Typed calls of the passkeys feature. */
export const passkeysApi = {
  list: () => request<PasskeyDto[]>("GET", OWN),
  remove: (id: number) => request<void>("DELETE", `${OWN}/${id}`),
  /** Options for `navigator.credentials.create()` on the name this page is open on. */
  registerOptions: () => request<RegistrationOptionsDto>("POST", `${OWN}/register/options`),
  register: (body: RegisterPasskeyDto) => request<PasskeyDto>("POST", `${OWN}/register`, body),
  signInOptions: () => request<PasskeySignInOptionsDto>("POST", "/v1/auth/passkey/options"),
  /** Answers the user and sets the session cookie. */
  signIn: (body: PasskeySignInDto) => request<AuthUser>("POST", "/v1/auth/passkey", body),
};
