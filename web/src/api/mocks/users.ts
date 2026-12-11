// Mock of `/api/v1/users`: the owner and two family members.
import type { NewUserDto } from "../generated/NewUserDto";
import type { RoleDto } from "../generated/RoleDto";
import type { UserDto } from "../generated/UserDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const START: UserDto[] = [
  { id: 1, username: "lucas", displayName: "Lucas Romano", role: "admin", avatarUpdatedAt: null, createdAt: "2026-12-10T15:52:00Z" },
  { id: 2, username: "ana", displayName: "Ana", role: "member", avatarUpdatedAt: null, createdAt: "2026-12-11T09:10:00Z" },
  { id: 3, username: "pedro", displayName: null, role: "member", avatarUpdatedAt: null, createdAt: "2026-12-11T09:12:00Z" },
];

let users = START;

/** Test seam: back to the three starting accounts. */
export function resetUsersMock(): void {
  users = START;
}

function create(body: NewUserDto): Response {
  const username = body.username.trim().toLowerCase();
  if (!/^[a-z0-9_.-]{3,32}$/.test(username)) return failure(400, "users_name_invalid", "bad name");
  if (body.password.length < 8) return json(400, { error: "short", code: "users_password_too_short", params: { min: "8" } });
  if (users.some((u) => u.username === username)) return json(409, { error: "taken", code: "users_name_taken", params: { name: username } });
  const user: UserDto = { id: Math.max(...users.map((u) => u.id)) + 1, username, displayName: null, role: body.role, avatarUpdatedAt: null, createdAt: new Date().toISOString() };
  users = [...users, user];
  return json(201, user);
}

/** Answers users requests; the signed-in mock user is account 1. */
export const usersMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path === "/api/v1/users") return method === "POST" ? create(body as NewUserDto) : json(200, users);
  const match = /^\/api\/v1\/users\/(\d+)(\/password)?$/.exec(path);
  if (!match) return undefined;
  const id = Number(match[1]);
  if (!users.some((u) => u.id === id)) return failure(404, "not_found", "no such user");
  if (match[2]) return noContent();
  if (id === 1 && method === "DELETE") return failure(409, "users_delete_self", "not yourself");
  if (id === 1) return failure(409, "users_change_own_role", "not yourself");
  if (method === "DELETE") users = users.filter((u) => u.id !== id);
  else users = users.map((u) => (u.id === id ? { ...u, role: (body as { role: RoleDto }).role } : u));
  return noContent();
};
