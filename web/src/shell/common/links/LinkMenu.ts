// The context menu of a link tile, shared by the desktop and the home screen.

import type { Link } from "@/api/links";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import { serverUrl } from "@/lib/serverUrl/serverAddresses";
import { removeLink } from "./linksStore";

export function linkMenuItems(link: Link, onEdit: (link: Link) => void): MenuItem[] {
  return [
    { label: t("links.open"), onSelect: () => window.open(serverUrl(link.url), "_blank", "noopener,noreferrer") },
    { label: t("links.edit"), onSelect: () => onEdit(link) },
    { kind: "separator" },
    // shortcut: removal shows no error if it fails; the tile simply stays.
    { label: t("links.remove"), danger: true, onSelect: () => void removeLink(link.id).catch(() => undefined) },
  ];
}
