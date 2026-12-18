import type { StoreSourceDto } from "@/api/apps";
import { t } from "@/i18n";

/** Downloaded source ids cannot contain a dot. Never identify a recipe by its display name. */
export const SELECTION = "laros.local";

/** Use a translated name for both sources that ship with the system. */
export function sourceName(source: StoreSourceDto) {
  if (source.id === SELECTION) return t("apps.store.selection");
  return source.builtin ? t("apps.store.known.builtin") : source.name;
}

const projects = {
  "laros--memos": "usememos/memos",
  "laros--excalidraw": "excalidraw/excalidraw",
  "laros--omni": "iib0011/omni-tools",
  "laros--kuma": "louislam/uptime-kuma",
  "laros--gitea": "go-gitea/gitea",
};

/** Reserve the lead shelf for the five local stories, even with a larger catalog. */
export function editorialPick(app: { id: string; storeId: string }) {
  return app.storeId === SELECTION && Object.hasOwn(projects, app.id);
}

/** A newer server may offer an app for which this UI does not yet have an article. */
export function selectionGuide(app: { id: string; storeId: string }) {
  if (!editorialPick(app)) return null;
  const id = app.id as keyof typeof projects;
  return {
    title: t(`apps.store.guide.${id}.title`),
    steps: t(`apps.store.guide.${id}.steps`),
    storage: t(`apps.store.guide.${id}.storage`),
    captions: [t(`apps.store.guide.${id}.first`), t(`apps.store.guide.${id}.second`)],
    project: "https://github.com/" + projects[id],
  };
}
