import type { StoreAppSummaryDto } from "@/api/apps";
import { isMessageKey, t, locale } from "@/i18n";
import directory from "./directory.json";
import { guideFor } from "./devices/guides";
import { categoryName } from "./logic";
import { SELECTION } from "./selection";

type Project = typeof directory.apps[number];
const projects = new Map(directory.apps.map((entry) => ["laros--" + entry.key, entry]));

/** Never attach first-party documentation to a similarly named community recipe. */
export function projectFor(app: Pick<StoreAppSummaryDto, "id" | "storeId">) {
  return app.storeId === SELECTION ? projects.get(app.id) : undefined;
}

function fold(text: string) {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase(locale);
}

function searchable(app: StoreAppSummaryDto, project: Project) {
  const purpose = "apps.store.directory.app." + project.repo;
  const guide = guideFor(project.repo);
  return fold([
    app.name, app.developer, app.tagline, categoryName(project.category),
    isMessageKey(purpose) ? t(purpose) : "", guide ? t(`devices.${guide.id}.title`) : "",
  ].join(" "));
}

/** The live catalog owns installability and versions. The directory contributes grouping, links and guides. */
export function directoryApps(apps: readonly StoreAppSummaryDto[], query: string, category: string) {
  const term = fold(query.trim());
  const recipes = new Map(apps.filter((app) => app.storeId === SELECTION).map((app) => [app.id, app]));
  const groups = new Map<string, StoreAppSummaryDto[]>();
  const categories = new Set<string>();
  let count = 0;
  let shown = 0;
  for (const [id, project] of projects) {
    const app = recipes.get(id);
    if (!app) continue;
    count++;
    categories.add(project.category);
    if (category && category !== project.category) continue;
    if (term && !searchable(app, project).includes(term)) continue;
    shown++;
    const group = groups.get(project.category);
    if (group) group.push(app);
    else groups.set(project.category, [app]);
  }
  return { count, shown, categories: [...categories], groups: [...groups] };
}
