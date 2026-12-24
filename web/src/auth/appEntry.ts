/** Where the server sends a browser that has to sign in before opening an app's address. */
const SIGN_IN_PATH = "/open-app";

/**
 * The server path that opens the app once there is a session, or `null` on any other page.
 * Only the query is taken from the address, so it can never lead out of this server; the
 * server checks which app the query names.
 */
export function appEntryUrl({ pathname, search }: Pick<Location, "pathname" | "search">): string | null {
  return pathname === SIGN_IN_PATH && search ? `/api/v1/auth/app-entry${search}` : null;
}
