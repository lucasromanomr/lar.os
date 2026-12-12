// The context menu of a link tile, shared by the desktop and the home screen.

import type { Link } from "@/api/links";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import { linkOpening, modes } from "./linkOpening";
import { openLink } from "./openLink";
import { removeLink } from "./linksStore";

export function linkMenuItems(link: Link, onEdit: (link: Link) => void): MenuItem[] {
  const selected = linkOpening(link);
  return [
    { label: t("links.open"), onSelect: () => openLink(link) },
    ...modes.filter((mode) => mode !== selected).map((mode) => ({
      label: t(`links.once.${mode}`), onSelect: () => openLink(link, mode),
    })),
    { kind: "separator" },
    { label: t("links.edit"), onSelect: () => onEdit(link) },
    { kind: "separator" },
    // shortcut: removal shows no error if it fails; the tile simply stays.
    { label: t("links.remove"), danger: true, onSelect: () => void removeLink(link.id).catch(() => undefined) },
  ];
}
