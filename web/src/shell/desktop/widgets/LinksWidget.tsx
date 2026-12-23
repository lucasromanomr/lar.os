import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { Link2 } from "@/design/icons";
import type { Link } from "@/api/links";
import { t } from "@/i18n";
import { followLink, linkAddress } from "../../common/links/openLink";
import { useServerAddresses } from "@/lib/serverUrl/serverAddresses";
import type { HomeWidget, WidgetSize } from "../../handheld/home/widgetModel";
import { LinkPicture } from "../../common/links/LinkPicture";
import { useLinks } from "../../common/links/linksStore";
import { Widget } from "./Widget";
import styles from "./Links.module.css";

/** Shortcuts that fit each size: a 2 x 2 grid, two rows of four, four rows of four. */
const FITS: Record<WidgetSize, number> = { small: 4, wide: 8, large: 16 };

/** The links a widget shows: the ones it picked, in its order, or every link. */
export function shownLinks(widget: HomeWidget, links: readonly Link[]): Link[] {
  const picked = widget.links ? widget.links.flatMap((id) => links.filter((link) => link.id === id)) : [...links];
  return picked.slice(0, FITS[widget.size]);
}

/** A grid of link shortcuts with their icons; a tap or click follows the saved choice. */
export function LinksWidget({ widget }: { widget: HomeWidget }) {
  useServerAddresses();
  useAppsOverview();
  const { links } = useLinks();
  const shown = shownLinks(widget, links);
  return (
    <Widget icon={Link2} tone="pink" title={t("widgets.links")}>
      {shown.length === 0 ? (
        <p className={styles.empty}>{t("widgets.links.empty")}</p>
      ) : (
        <ul className={styles.grid} data-size={widget.size}>
          {shown.map((link) => (
            <li key={link.id}>
              <a className={styles.link} href={linkAddress(link) ?? "#"} onClick={(event) => followLink(event, link)} target="_blank" rel="noopener noreferrer" draggable={false}>
                <LinkPicture link={link} size={widget.size === "small" ? 36 : 40} />
                <span className={styles.label}>{link.title}</span>
              </a>
            </li>
          ))}
        </ul>
      )}
    </Widget>
  );
}
