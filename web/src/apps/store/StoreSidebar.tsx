import { useSavedApps } from "./SavedApps";
import { Download, FolderPin, Layers, LayoutGrid, Package, Sparkles } from "@/design/icons";
import type { IconComponent } from "@/design/icons";
import type { StoreCategoryDto } from "@/api/apps";
import { AppIcon, SearchField, Sidebar, SidebarItem, SidebarSection, type Tone } from "@/design";
import { t, type MessageKey } from "@/i18n";
import { categoryGlyph, categoryName } from "./logic";
import { sameView, type StoreView } from "./view";
import styles from "./Store.module.css";

type Props = {
  view: StoreView;
  categories: readonly StoreCategoryDto[];
  /** How many installed apps came from the store, and how many have an update waiting. */
  counts: { installed: number; updates: number };
  search: string;
  onSearch: (text: string) => void;
  onNavigate: (view: StoreView) => void;
};

type Entry = { view: StoreView; label: MessageKey; icon: IconComponent; tone: Tone; count?: number };

/** Search on top, then Discover, the store's own lists and every category with its app count. */
export function StoreSidebar({ view, categories, counts, search, onSearch, onNavigate }: Props) {
  const saved = useSavedApps();
  const entries: Entry[] = [
    { view: { kind: "discover" }, label: "apps.store.discover", icon: Sparkles, tone: "blue" },
    { view: { kind: "all" }, label: "apps.store.all", icon: LayoutGrid, tone: "indigo" },
    { view: { kind: "saved" }, label: "apps.store.saved", icon: FolderPin, tone: "purple", count: saved.items.length },
    { view: { kind: "installed" }, label: "apps.store.installed", icon: Package, tone: "green", count: counts.installed },
    { view: { kind: "updates" }, label: "apps.store.updates", icon: Download, tone: "orange", count: counts.updates },
    { view: { kind: "sources" }, label: "apps.store.sources", icon: Layers, tone: "graphite" },
  ];
  return (
    <Sidebar label={t("apps.store")}>
      <div className={styles.sidebarSearch}>
        <SearchField value={search} onChange={onSearch} placeholder={t("apps.store.search")} clearLabel={t("common.clear")} />
      </div>
      <SidebarSection title={t("apps.store")}>
        {entries.map((e) => (
          <SidebarItem
            key={e.label}
            label={t(e.label)}
            icon={<AppIcon icon={e.icon} tone={e.tone} size={28} />}
            trailing={e.count || undefined}
            selected={sameView(view, e.view)}
            onSelect={() => onNavigate(e.view)}
          />
        ))}
      </SidebarSection>
      <SidebarSection title={t("apps.store.categories")}>
        {categories.map((c) => {
          const glyph = categoryGlyph(c.name);
          return (
            <SidebarItem
              key={c.name}
              label={categoryName(c.name)}
              icon={<AppIcon icon={glyph.icon} tone={glyph.tone} size={28} />}
              trailing={c.count}
              selected={view.kind === "category" && view.name === c.name}
              onSelect={() => onNavigate({ kind: "category", name: c.name })}
            />
          );
        })}
      </SidebarSection>
    </Sidebar>
  );
}
