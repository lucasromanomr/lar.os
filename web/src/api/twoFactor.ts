// Two-factor sign-in: one's own setup under `/api/v1/account/two-factor`, the administrators'
// reset under `/api/v1/two-factor`, and the code step of sign-in under `/api/v1/auth/two-factor`.
import type { AuthUser } from "./contracts";
import { request } from "./client";
import type { RecoveryCodesDto } from "./generated/RecoveryCodesDto";
import type { SecondFactorDto } from "./generated/SecondFactorDto";
import type { SetupKeyDto } from "./generated/SetupKeyDto";
import type { TwoFactorStatusDto } from "./generated/TwoFactorStatusDto";
import type { TwoFactorUsersDto } from "./generated/TwoFactorUsersDto";

const OWN = "/v1/account/two-factor";

/** Typed calls of the two-factor feature. */
export const twoFactorApi = {
  status: () => request<TwoFactorStatusDto>("GET", OWN),
  /** After the password: a pending key to scan; sign-in changes only after {@link twoFactorApi.confirm}. */
  setup: (password: string) => request<SetupKeyDto>("POST", `${OWN}/setup`, { password }),
  /** The first code from the app turns two-factor on; answers the recovery codes, shown once. */
  confirm: (code: string) => request<RecoveryCodesDto>("POST", `${OWN}/confirm`, { code }),
  turnOff: (password: string) => request<void>("POST", `${OWN}/off`, { password }),
  renewCodes: (password: string) => request<RecoveryCodesDto>("POST", `${OWN}/recovery-codes`, { password }),
  /** Ids of the users with two-factor on (administrators only). */
  users: () => request<TwoFactorUsersDto>("GET", "/v1/two-factor/users"),
  /** Turns another user's two-factor off, for a lost phone (administrators only). */
  reset: (userId: number) => request<void>("DELETE", `/v1/two-factor/users/${userId}`),
  /** The code step of sign-in: answers the user and sets the session cookie. */
  signIn: (body: SecondFactorDto) => request<AuthUser>("POST", "/v1/auth/two-factor", body),
};
