import type { NewShareLink } from "@/api/shareLinks";

export type Expiry = "1d" | "7d" | "30d" | "never";

export const EXPIRIES: readonly Expiry[] = ["1d", "7d", "30d", "never"];

const DAY_SECONDS = 86_400;
const EXPIRY_SECONDS: Record<Expiry, number | null> = { "1d": DAY_SECONDS, "7d": 7 * DAY_SECONDS, "30d": 30 * DAY_SECONDS, never: null };

/** What the owner picks in the share dialog. Empty strings mean "off". */
export type ShareOptions = { expiry: Expiry; password: string; maxDownloads: string };

export const DEFAULT_OPTIONS: ShareOptions = { expiry: "7d", password: "", maxDownloads: "" };

/** Same minimum the server applies to link passwords. */
export const MIN_PASSWORD = 8;
export const MAX_DOWNLOADS = 1_000_000;

export type OptionProblem = "password" | "downloads";

/** The first option the server would refuse, or null when the form can be sent. */
export function optionProblem(options: ShareOptions): OptionProblem | null {
  // Counted in code points, as the server does: an emoji is one character, not two.
  if (options.password !== "" && [...options.password].length < MIN_PASSWORD) return "password";
  if (options.maxDownloads !== "") {
    const n = Number(options.maxDownloads);
    if (!Number.isInteger(n) || n < 1 || n > MAX_DOWNLOADS) return "downloads";
  }
  return null;
}

/** Body of the create call for `path`. */
export function toRequest(path: string, options: ShareOptions): NewShareLink {
  const body: NewShareLink = { path, expiresInSeconds: EXPIRY_SECONDS[options.expiry] };
  if (options.password !== "") body.password = options.password;
  if (options.maxDownloads !== "") body.maxDownloads = Number(options.maxDownloads);
  return body;
}

/** Full address to send: the page lives on this same server. */
export function shareUrl(urlPath: string, origin: string): string {
  return new URL(urlPath, origin).toString();
}
