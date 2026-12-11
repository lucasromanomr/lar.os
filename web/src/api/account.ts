// The signed-in person's own account (`/api/v1/account`): profile, avatar, password, sessions.
import { request } from "./client";
import type { ChangePasswordDto } from "./generated/ChangePasswordDto";
import type { ProfileDto } from "./generated/ProfileDto";
import type { RevokedSessionsDto } from "./generated/RevokedSessionsDto";
import type { SessionDto } from "./generated/SessionDto";

/** Typed calls of the account feature. */
export const accountApi = {
  profile: () => request<ProfileDto>("GET", "/v1/account/profile"),
  /** A blank name clears it; answers the new profile. */
  setDisplayName: (displayName: string) => request<ProfileDto>("PATCH", "/v1/account/profile", { displayName }),
  /** `image` is a PNG, JPEG or WebP of at most 512 KB (see `avatarImage.ts`). */
  setAvatar: (image: Blob) => request<ProfileDto>("PUT", "/v1/account/avatar", image),
  removeAvatar: () => request<ProfileDto>("DELETE", "/v1/account/avatar"),
  changePassword: (body: ChangePasswordDto) => request<void>("POST", "/v1/account/password", body),
  sessions: () => request<SessionDto[]>("GET", "/v1/account/sessions"),
  revokeSession: (id: number) => request<void>("DELETE", `/v1/account/sessions/${id}`),
  revokeOtherSessions: () => request<RevokedSessionsDto>("POST", "/v1/account/sessions/revoke-others"),
};

/** Where the avatar image is served, versioned by its change time so a new one is never hidden by the cache. */
export function avatarUrl(profile: ProfileDto): string | null {
  return profile.avatarUpdatedAt ? `/api/v1/account/avatar?v=${encodeURIComponent(profile.avatarUpdatedAt)}` : null;
}
