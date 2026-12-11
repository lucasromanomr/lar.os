// Accounts of the server, for administrators (`/api/v1/users`).
import { request } from "./client";
import type { NewUserDto } from "./generated/NewUserDto";
import type { RoleDto } from "./generated/RoleDto";
import type { UserDto } from "./generated/UserDto";

/** Typed calls of the users feature. */
export const usersApi = {
  list: () => request<UserDto[]>("GET", "/v1/users"),
  create: (user: NewUserDto) => request<UserDto>("POST", "/v1/users", user),
  setRole: (id: number, role: RoleDto) => request<void>("PATCH", `/v1/users/${id}`, { role }),
  /** Sets a forgotten password; that person's sessions end. */
  resetPassword: (id: number, password: string) => request<void>("POST", `/v1/users/${id}/password`, { password }),
  remove: (id: number) => request<void>("DELETE", `/v1/users/${id}`),
};

/** Where a user's photo is served, versioned like the own one; `null` without a photo. */
export function userAvatarUrl(user: UserDto): string | null {
  return user.avatarUpdatedAt ? `/api/v1/users/${user.id}/avatar?v=${encodeURIComponent(user.avatarUpdatedAt)}` : null;
}
