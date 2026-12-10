import { Sparkles } from "@/design/icons";
import type { StoreCategoryDto } from "@/api/apps";
import { AppIcon, SearchField, Sidebar, SidebarItem, SidebarSection } from "@/design";
import { t } from "@/i18n";
import { categoryGlyph, categoryName } from "./logic";
import type { StoreView } from "./view";
import styles from "./Store.module.css";

type Props = {
  view: StoreView;
  categories: readonly StoreCategoryDto[];
  search: string;
  onSearch: (text: string) => void;
  onNavigate: (view: StoreView) => void;
};

/** Search on top, then Discover and every category with its app count. */
export function StoreSidebar({ view, categories, search, onSearch, onNavigate }: Props) {
  return (
    <Sidebar label={t("apps.store")}>
      <div className={styles.sidebarSearch}>
        <SearchField value={search} onChange={onSearch} placeholder={t("apps.store.search")} clearLabel={t("common.clear")} />
      </div>
      <SidebarSection title={t("apps.store")}>
        <SidebarItem
          label={t("apps.store.discover")}
          icon={<AppIcon icon={Sparkles} tone="blue" size={28} />}
          selected={view.kind === "discover"}
          onSelect={() => onNavigate({ kind: "discover" })}
        />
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
