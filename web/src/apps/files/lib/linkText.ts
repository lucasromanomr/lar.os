import type { ShareLink } from "@/api/shareLinks";
import { locale, t } from "@/i18n";

const dates = new Intl.DateTimeFormat(locale, { dateStyle: "medium" });

/** "Expires 17 Dec 2026", "Never expires" or, once past, "Expired 17 Dec 2026". */
export function expiryText(link: Pick<ShareLink, "expiresAt">, now: Date): string {
  if (!link.expiresAt) return t("files.links.neverExpires");
  const at = new Date(link.expiresAt);
  return t(at <= now ? "files.links.expired" : "files.links.expires", { date: dates.format(at) });
}

/** "2 downloads" or "2 of 10 downloads". */
export function downloadsText(link: Pick<ShareLink, "downloads" | "maxDownloads">): string {
  return link.maxDownloads === null
    ? t("files.links.downloads", { n: link.downloads })
    : t("files.links.downloadsOf", { n: link.downloads, max: link.maxDownloads });
}
