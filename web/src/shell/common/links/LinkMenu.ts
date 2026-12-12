// The context menu of a link tile, shared by the desktop and the home screen.

import type { Link } from "@/api/links";
import type { MenuItem } from "@/design";
import { t } from "@/i18n";
import { linkOpening, modes } from "./linkOpening";
import { linkAddress, openLink } from "./openLink";
import type { LinkAction } from "./useLinkActions";

export function linkMenuItems(link: Link, run: LinkAction): MenuItem[] {
  const selected = linkOpening(link);
  return [
    { label: t("links.open"), onSelect: () => openLink(link) },
    ...modes.filter((mode) => mode !== selected).map((mode) => ({
      label: t(`links.once.${mode}`), onSelect: () => openLink(link, mode),
    })),
    { kind: "separator" },
    { label: t("links.copy"), disabled: !linkAddress(link), onSelect: () => run(link, "copy") },
    { label: t("links.edit"), onSelect: () => run(link, "edit") },
    { kind: "separator" },
    { label: t("links.remove"), danger: true, onSelect: () => run(link, "remove") },
  ];
}
