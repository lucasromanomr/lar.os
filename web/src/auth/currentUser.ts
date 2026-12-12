// Who is signed in, for the parts of the UI that differ by role (apps and Settings pages only
// administrators may use). The server enforces the same limits; this only hides what would fail.

import type { AuthUser } from "@/api/contracts";

let current: AuthUser | null = null;

/** Called whenever the sign-in state changes. */
export function setCurrentUser(user: AuthUser | null): void {
  current = user;
}

/** Whether the signed-in user runs the server. True before anyone signs in, so nothing flickers in tests. */
export function isAdmin(): boolean {
  return current?.role !== "member";
}

/** Identifies the signed-in account for browser-local preferences. */
export function currentUsername(): string | undefined {
  return current?.username;
}
