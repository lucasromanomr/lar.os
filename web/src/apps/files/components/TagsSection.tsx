import { SidebarItem, SidebarSection } from "@/design";
import { t } from "@/i18n";
import type { Location } from "../lib/history";
import { TAG_COLORS, TAG_TONE } from "../lib/tags";
import styles from "./TagDots.module.css";

export type TagsSectionProps = {
  location: Location;
  onSelect: (location: Location) => void;
};

/** "Tags": one entry per colour that opens every item tagged with it. */
export function TagsSection({ location, onSelect }: TagsSectionProps) {
  return (
    <SidebarSection title={t("files.tags.section")}>
      {TAG_COLORS.map((color) => (
        <SidebarItem
          key={color}
          label={t(`files.tags.${color}`)}
          icon={<span className={styles.swatch} data-tone={TAG_TONE[color]} aria-hidden="true" />}
          selected={location.kind === "tag" && location.color === color}
          onSelect={() => onSelect({ kind: "tag", color })}
        />
      ))}
    </SidebarSection>
  );
}
