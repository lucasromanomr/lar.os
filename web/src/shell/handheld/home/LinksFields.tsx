import { ListGroup, ListRow, Toggle } from "@/design";
import { t } from "@/i18n";
import { LinkPicture } from "../../common/links/LinkPicture";
import { useLinks } from "../../common/links/linksStore";
import type { HomeWidget, WidgetPatch } from "./widgetModel";

/**
 * Which links a shortcuts widget shows. All of them until one is turned off; turning the last
 * one off goes back to all, since an empty widget helps nobody.
 */
export function LinksFields({ widget, onPatch }: { widget: HomeWidget; onPatch: (patch: WidgetPatch) => void }) {
  const { links } = useLinks();
  const shown = widget.links ?? links.map((link) => link.id);
  const toggle = (id: number) => {
    const next = shown.includes(id) ? shown.filter((other) => other !== id) : links.map((link) => link.id).filter((other) => other === id || shown.includes(other));
    onPatch({ links: next.length === 0 || next.length === links.length ? undefined : next });
  };
  return (
    <ListGroup title={t("home.links.shown")} footer={links.length === 0 ? t("widgets.links.empty") : undefined}>
      {links.map((link) => (
        <ListRow
          key={link.id}
          leading={<LinkPicture link={link} size={28} />}
          title={link.title}
          trailing={<Toggle checked={shown.includes(link.id)} label={link.title} onChange={() => toggle(link.id)} />}
        />
      ))}
    </ListGroup>
  );
}
