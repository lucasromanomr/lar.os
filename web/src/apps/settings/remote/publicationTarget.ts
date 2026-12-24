import type { RouteDto } from "@/api/generated/RouteDto";
import type { MessageKey } from "@/i18n";

type Label = { name: string } | { key: MessageKey };

/** Only a successful, complete route list can tell if a publication has lost its app route. */
export function publicationTarget(routeId: number | null, routes: readonly RouteDto[] | null): Label {
  if (routeId === null) return { key: "settings.remote.publications.self" };
  if (!routes) return { key: "settings.remote.publications.appUnknown" };
  const route = routes.find((item) => item.id === routeId);
  return route ? { name: route.appId ?? route.hostname } : { key: "settings.remote.publications.appMissing" };
}
