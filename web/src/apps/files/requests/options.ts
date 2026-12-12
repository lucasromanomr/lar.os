import { ApiError } from "@/api/client";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";

export const MIB = 1024 * 1024;
export const DAY = 86400;

export function deadline(seconds: number) {
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(seconds * 1000);
}

export function bytes(value: number) {
  return formatBytes(value, locale);
}

/** A local browser address is not a public URL. A hostname alone cannot prove reachability. */
export function reachability(host: string) {
  if (/^(localhost|127\.|\[::1\]$)/i.test(host)) return t("fileRequests.loopback");
  if (!host.includes(".") && !host.includes(":") ||
    /(?:\.local$|\.lan$|\.home\.arpa$)|^(?:10\.|192\.168\.|172\.(?:1[6-9]|2\d|3[01])\.|169\.254\.|\[f[cd]|\[fe[89ab])/i.test(host)) {
    return t("fileRequests.local");
  }
  return t("fileRequests.reach");
}

export function sendFailure(error: unknown) {
  if (error instanceof ApiError) {
    if (error.status === 404) return t("fileRequests.closed");
    if (error.status === 409) return t("fileRequests.full");
    if (error.status === 429) return t("fileRequests.busy");
    if (error.code === "file_request_timeout") return t("fileRequests.timeout");
    if (error.status === 400) return t("fileRequests.invalid");
  }
  return t("fileRequests.failed");
}
