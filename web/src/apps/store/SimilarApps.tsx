import { SELECTION } from "./selection";
import { storeApi, type StoreAppDto, type StoreAppSummaryDto } from "@/api/apps";
import { Section } from "@/design";
import { t } from "@/i18n";
import { useAsync } from "@/lib/useAsync";
import { AppGrid } from "./AppTile";

/** How many similar apps the product page shows. */
const MAX = 6;

/** Other apps of the same category that run here, the store's own first, without `id`. */
export function similarTo(id: string, apps: readonly StoreAppSummaryDto[]): StoreAppSummaryDto[] {
  const others = apps.filter((a) => a.id !== id && a.runsHere);
  const rank = (store: string) => store === SELECTION ? 0 : store === "casaos" ? 1 : 2;
  return others.sort((a, b) => rank(a.storeId) - rank(b.storeId)).slice(0, MAX);
}

/** "Similar apps" at the bottom of a product page; nothing while loading, on failure or when none. */
export function SimilarApps({ app, onOpenApp }: { app: StoreAppDto; onOpenApp: (id: string) => void }) {
  const list = useAsync(`similar:${app.category}`, () => (app.category ? storeApi.apps({ category: app.category }) : Promise.resolve([])));
  const similar = similarTo(app.id, list.data ?? []);
  if (similar.length === 0) return null;
  return (
    <Section inset={false} title={t("apps.store.similar")}>
      <AppGrid apps={similar} onOpen={onOpenApp} />
    </Section>
  );
}
