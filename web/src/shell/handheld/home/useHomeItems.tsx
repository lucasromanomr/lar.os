import { EyeOff, PanelBottom } from "@/design/icons";
import { type RefObject, useEffect } from "react";
import type { SystemSummaryDto } from "@/api/generated/SystemSummaryDto";
import type { LinkAction } from "../../common/links/useLinkActions";
import { findApp, visibleApps } from "@/apps/registry";
import type { AppManifest } from "@/apps/types";
import { t } from "@/i18n";
import { NowPlaying, currentTrack, usePlayer } from "../../common/player";
import { loadLinks, useLinks } from "../../common/links/linksStore";
import { useMetrics } from "../../common/useMetrics";
import { ServerCard } from "../ServerCard";
import { AppTile } from "./AppTile";
import { InstalledTile } from "./InstalledTile";
import { useAppIcons } from "../../common/presence/useAppIcons";
import { addToDock, addToDockAt, dockIds, hideApp, homeEntries, installedId } from "./homeApps";
import { FULL, type PagerItem } from "./HomePager";
import type { Pin } from "./homeLayout";
import { homeCells } from "./widgetModel";
import { updateHome, useHomeLayout } from "./homeStore";
import { LinkTile } from "./LinkTile";
import { type GridControl, useGridDrag } from "./useGridDrag";
import { WidgetTile } from "./WidgetTile";

type Options = {
  summary: SystemSummaryDto | null;
  editing: boolean;
  onOpen: (id: string) => void;
  onEditHome: () => void;
  onCustomize: (id: string) => void;
  onLinkAction: LinkAction;
  pager: RefObject<GridControl | null>;
  /** How many apps the Dock holds on this screen. */
  dockMax: number;
};

// Functions, not constants: what the user may open is known only after sign-in.
const KNOWN = () => visibleApps().map((app) => app.id);
const PINNED = () => visibleApps().filter((app) => app.pinned).map((app) => app.id);
const apps = (ids: readonly string[]) => ids.map(findApp).filter((app): app is AppManifest => app !== undefined);

/**
 * Everything the home screen shows, in order and with its size in grid cells: the server card,
 * this device's widgets, the player while music plays, the apps not in the Dock (with the page
 * breaks placed by hand) and the link shortcuts; plus the Dock's apps. While editing, every item
 * drags to any cell of any page and stays exactly where it is dropped.
 */
export function useHomeItems(options: Options): { items: PagerItem[]; target: (Pin & { w: number; h: number }) | null; dock: AppManifest[] } {
  const { summary, editing, onOpen, onEditHome, onCustomize, onLinkAction, pager, dockMax } = options;
  const layout = useHomeLayout();
  const metrics = useMetrics();
  const playing = currentTrack(usePlayer()) !== undefined;
  const { links } = useLinks();
  useEffect(() => {
    // A failed load shows no links; the next sign-in tries again.
    loadLinks().catch(() => undefined);
  }, []);
  const dock = dockIds(layout, KNOWN(), PINNED(), dockMax);
  const entries = homeEntries(layout, KNOWN(), dock);
  const installed = (useAppIcons() ?? []).filter((entry) => !layout.hidden.includes(installedId(entry.appId)));
  const grid = useGridDrag(pager, (pins) => updateHome((l) => ({ ...l, pins })), {
    // System apps go into the Dock while it has room; widgets, links and installed apps stay on the pages.
    accepts: (id) => id.startsWith("app:") && dock.length < dockMax,
    drop: (id, index) => updateHome((l) => addToDockAt(l, dock, id.slice("app:".length), index, dockMax)),
  });
  const drag = (id: string) => ({ begin: grid.begin(id), lifted: grid.dragging === id });

  let breakBefore = false;
  const appItems: PagerItem[] = [];
  for (const entry of entries) {
    if (entry.kind === "break") {
      breakBefore = true;
      continue;
    }
    const app = findApp(entry.id);
    if (!app) continue;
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
      drag: drag(`app:${app.id}`),
    });
    breakBefore = false;
  }

  const items: PagerItem[] = [
    { id: "server", w: FULL, h: 1, node: <ServerCard summary={summary} />, drag: drag("server") },
    ...layout.widgets.map((widget) => ({
      id: `widget:${widget.id}`,
      ...homeCells(widget.size, FULL),
      node: <WidgetTile widget={widget} metrics={metrics} summary={summary} editing={editing} dragged={grid.dragged} onEditHome={onEditHome} onCustomize={onCustomize} />,
      drag: drag(`widget:${widget.id}`),
    })),
    ...(playing ? [{ id: "player", w: FULL, h: 2, node: <NowPlaying className="material" />, drag: drag("player") }] : []),
    ...appItems,
    ...installed.map((entry) => {
      const id = installedId(entry.appId);
      return { id, w: 1, h: 1, node: <InstalledTile entry={entry} editing={editing} onEditHome={onEditHome} onHide={() => updateHome((l) => hideApp(l, id))} />, drag: drag(id) };
    }),
    ...links.map((link) => ({ id: `link:${link.id}`, w: 1, h: 1, node: <LinkTile link={link} onAction={onLinkAction} />, drag: drag(`link:${link.id}`) })),
  ];
  return { items, target: grid.target, dock: apps(dock) };
}
