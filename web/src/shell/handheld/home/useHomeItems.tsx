import { EyeOff, PanelBottom } from "@/design/icons";
import { type RefObject, useEffect } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { Link } from "@/api/links";
import { APPS, findApp } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { t } from "@/i18n";
import { NowPlaying, currentTrack, usePlayer } from "../../common/player";
import { loadLinks, useLinks } from "../../common/links/linksStore";
import { useMetrics } from "../../common/useMetrics";
import { ServerCard } from "../ServerCard";
import { AppTile } from "./AppTile";
import { addToDock, dockIds, hideApp, homeEntries, moveApp, moveToNewPage } from "./homeApps";
import { FULL, type PagerControl, type PagerItem } from "./HomePager";
import { move } from "./homeLayout";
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
  pager: RefObject<PagerControl | null>;
  /** How many apps the Dock holds on this screen. */
  dockMax: number;
};

const KNOWN = APPS.map((app) => app.id);
const PINNED = APPS.filter((app) => app.pinned).map((app) => app.id);
const apps = (ids: readonly string[]) => ids.map(findApp).filter((app): app is AppManifest => app !== undefined);

/**
 * Everything the home screen shows, in order and with its size in grid cells: the server card,
 * this device's widgets, the player while music plays, the apps not in the Dock (with the page
 * breaks placed by hand) and the link shortcuts; plus the Dock's apps. Widgets and apps drag to
 * reorder while editing; holding one at a screen edge turns the page, and an app dropped on the
 * spare last page starts a page of its own.
 */
export function useHomeItems(options: Options): { items: PagerItem[]; sorting: boolean; dock: AppManifest[] } {
  const { summary, editing, onOpen, onEditHome, onCustomize, onEditLink, pager, dockMax } = options;
  const layout = useHomeLayout();
  const metrics = useMetrics();
  const playing = currentTrack(usePlayer()) !== undefined;
  const { links } = useLinks();
  useEffect(() => {
    // A failed load shows no links; the next sign-in tries again.
    loadLinks().catch(() => undefined);
  }, []);
  const dock = dockIds(layout, KNOWN, PINNED, dockMax);
  const entries = homeEntries(layout, KNOWN, dock);
  const onEdge = (direction: -1 | 1) => pager.current?.flip(direction) ?? false;
  const widgetSort = useReorder((from, to) => updateHome((l) => ({ ...l, widgets: move(l.widgets, from, to) })), { onEdge });
  const appSort = useReorder((from, to) => updateHome((l) => ({ ...l, apps: moveApp(entries, from, to) })), {
    onEdge,
    droppedElsewhere: () => pager.current?.onSparePage() ?? false,
    onDropElsewhere: (from) => updateHome((l) => ({ ...l, apps: moveToNewPage(entries, from) })),
  });

  let appIndex = 0;
  let breakBefore = false;
  const appItems: PagerItem[] = [];
  for (const entry of entries) {
    if (entry.kind === "break") {
      breakBefore = true;
      continue;
    }
    const app = findApp(entry.id);
    if (!app) continue;
    const index = appIndex++;
    const name = t(app.titleKey);
    const hide = () => updateHome((l) => hideApp(l, app.id));
    appItems.push({
      id: `app:${app.id}`,
      w: 1,
      h: 1,
      newPage: breakBefore,
      node: (
        <AppTile
          app={app}
          onOpen={onOpen}
          editing={editing}
          onEditHome={onEditHome}
          actions={[
            ...(dock.length < dockMax ? [{ label: t("home.addToDock"), icon: <PanelBottom />, onSelect: () => updateHome((l) => addToDock(l, dock, app.id, dockMax)) }] : []),
            { label: t("home.removeApp"), icon: <EyeOff />, onSelect: hide },
          ]}
          remove={{ label: t("home.removeAppNamed", { name }), onRemove: hide }}
        />
      ),
      sort: { group: "apps", index, begin: appSort.begin, lifted: appSort.dragging === index },
    });
    breakBefore = false;
  }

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
    ...appItems,
    ...links.map((link) => ({ id: `link:${link.id}`, w: 1, h: 1, node: <LinkTile link={link} onEdit={onEditLink} /> })),
  ];
  return { items, sorting: widgetSort.dragging !== null || appSort.dragging !== null, dock: apps(dock) };
}
