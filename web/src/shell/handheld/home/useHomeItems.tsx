import { useEffect } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { APPS } from "@/apps/registry";
import { NowPlaying, currentTrack, usePlayer } from "../../common/player";
import { loadLinks, useLinks } from "../../common/links/linksStore";
import { useMetrics } from "../../common/useMetrics";
import { ServerCard } from "../ServerCard";
import { AppTile } from "./AppTile";
import { FULL, type PagerItem } from "./HomePager";
import { move, ordered } from "./homeLayout";
import { updateHome, useHomeLayout } from "./homeStore";
import { LinkTile } from "./LinkTile";
import { useReorder } from "./useReorder";
import { WidgetTile } from "./WidgetTile";

type Options = {
  summary: SystemSummaryDto | null;
  editing: boolean;
  onOpen: (id: string) => void;
  onEditHome: () => void;
  onCustomize: (id: string) => void;
  onEditLink: (link: Link) => void;
};

/**
 * Everything the home screen shows, in order and with its size in grid cells: the server card,
 * this device's widgets, the player while music plays, the apps and the link shortcuts.
 * Widgets and apps each drag to reorder among themselves while editing.
 */
export function useHomeItems({ summary, editing, onOpen, onEditHome, onCustomize, onEditLink }: Options): { items: PagerItem[]; sorting: boolean } {
  const layout = useHomeLayout();
  const metrics = useMetrics();
  const playing = currentTrack(usePlayer()) !== undefined;
  const { links } = useLinks();
  useEffect(() => {
    // A failed load shows no links; the next sign-in tries again.
    loadLinks().catch(() => undefined);
  }, []);
  const apps = ordered(APPS, layout.apps);
  const widgetSort = useReorder((from, to) => updateHome((l) => ({ ...l, widgets: move(l.widgets, from, to) })));
  const appSort = useReorder((from, to) => updateHome((l) => ({ ...l, apps: move(apps.map((app) => app.id), from, to) })));

  const items: PagerItem[] = [
    { id: "server", w: FULL, h: 1, node: <ServerCard summary={summary} /> },
    ...layout.widgets.map((widget, index) => ({
      id: `widget:${widget.id}`,
      w: widget.size === "small" ? 2 : FULL,
      h: 2,
      node: <WidgetTile widget={widget} metrics={metrics} summary={summary} editing={editing} dragged={widgetSort.dragged} onEditHome={onEditHome} onCustomize={onCustomize} />,
      sort: { group: "widgets", index, begin: widgetSort.begin, lifted: widgetSort.dragging === index },
    })),
    ...(playing ? [{ id: "player", w: FULL, h: 2, node: <NowPlaying className="material" /> }] : []),
    ...apps.map((app, index) => ({
      id: `app:${app.id}`,
      w: 1,
      h: 1,
      node: <AppTile app={app} onOpen={onOpen} editing={editing} onEditHome={onEditHome} />,
      sort: { group: "apps", index, begin: appSort.begin, lifted: appSort.dragging === index },
    })),
    ...links.map((link) => ({ id: `link:${link.id}`, w: 1, h: 1, node: <LinkTile link={link} onEdit={onEditLink} /> })),
  ];
  return { items, sorting: widgetSort.dragging !== null || appSort.dragging !== null };
}
