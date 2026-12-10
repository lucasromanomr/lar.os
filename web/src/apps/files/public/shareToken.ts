// The public share page lives at `/s/<token>`; the token is base64url without padding.

const SHARE_PATH = /^\/s\/([A-Za-z0-9_-]{16,128})\/?$/;

/** The share token in a page path, or `null` when the path is not a share page. */
export function shareTokenFrom(pathname: string): string | null {
  return SHARE_PATH.exec(pathname)?.[1] ?? null;
}
