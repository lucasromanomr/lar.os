// Mock of `/api/v1/account`: the signed-in user, three sessions (this browser, an iPhone, a Mac).
import type { ProfileDto } from "../generated/ProfileDto";
import type { SessionDto } from "../generated/SessionDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const MINUTE = 60_000;
const ago = (ms: number) => new Date(Date.now() - ms).toISOString();

const START_PROFILE: ProfileDto = { username: "lucas", displayName: "Lucas Romano", avatarUpdatedAt: null, createdAt: "2026-12-10T15:52:00Z" };
const START_SESSIONS: SessionDto[] = [
  { id: 1, current: true, createdAt: ago(3 * 60 * MINUTE), lastSeenAt: ago(0), expiresAt: ago(-30 * 1440 * MINUTE), ip: "192.168.8.20",
    userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15" },
  { id: 2, current: false, createdAt: ago(2 * 1440 * MINUTE), lastSeenAt: ago(12 * MINUTE), expiresAt: ago(-28 * 1440 * MINUTE), ip: "100.101.102.110",
    userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 26_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1" },
  { id: 3, current: false, createdAt: ago(9 * 1440 * MINUTE), lastSeenAt: ago(3 * 1440 * MINUTE), expiresAt: ago(-21 * 1440 * MINUTE), ip: "192.168.8.31",
    userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36" },
];

let profile = START_PROFILE;
let password = "secret-pass";
let sessions = START_SESSIONS;

/** Test seam: back to the starting profile, password and sessions. */
export function resetAccountMock(): void {
  profile = START_PROFILE;
  password = "secret-pass";
  sessions = START_SESSIONS;
}

function changePassword(body: { currentPassword: string; newPassword: string }): Response {
  if (body.currentPassword !== password) return failure(400, "account_wrong_password", "the current password is wrong");
  if (body.newPassword.length < 8) return json(400, { error: "too short", code: "account_password_too_short", params: { min: "8" } });
  password = body.newPassword;
  sessions = sessions.filter((s) => s.current);
  return noContent();
}

/** Answers account requests. */
export const accountMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (!path.startsWith("/api/v1/account/")) return undefined;
  if (path === "/api/v1/account/profile") {
    if (method === "PATCH") profile = { ...profile, displayName: (body as { displayName: string }).displayName.trim() || null };
    return json(200, profile);
  }
  if (path === "/api/v1/account/avatar" && method !== "GET") {
    profile = { ...profile, avatarUpdatedAt: method === "PUT" ? new Date().toISOString() : null };
    return json(200, profile);
  }
  if (path === "/api/v1/account/password" && method === "POST") return changePassword(body as { currentPassword: string; newPassword: string });
  if (path === "/api/v1/account/sessions") return json(200, sessions);
  if (path === "/api/v1/account/sessions/revoke-others" && method === "POST") {
    const revoked = sessions.filter((s) => !s.current).length;
    sessions = sessions.filter((s) => s.current);
    return json(200, { revoked });
  }
  const id = Number(path.split("/").pop());
  if (method === "DELETE" && path.startsWith("/api/v1/account/sessions/")) {
    if (!sessions.some((s) => s.id === id)) return failure(404, "not_found", "session not found");
    sessions = sessions.filter((s) => s.id !== id);
    return noContent();
  }
  return undefined;
};
