import { Cloud, Download, FileText, Film, Folder, House, Link2, Trash2, type IconComponent } from "@/design/icons";
import { AppIcon, Sidebar, SidebarItem, SidebarSection, type Tone } from "@/design";
import { t } from "@/i18n";
import { sameLocation, type Location } from "../lib/history";
import { FAVORITES } from "../lib/places";
import { DiskUsage } from "./DiskUsage";
import { VolumeItems } from "./VolumeItems";

const LOOKS: Record<string, { icon: IconComponent; tone: Tone }> = {
  "": { icon: House, tone: "blue" },
  Documents: { icon: FileText, tone: "indigo" },
  Downloads: { icon: Download, tone: "green" },
  Media: { icon: Film, tone: "pink" },
};

const FALLBACK = { icon: Folder, tone: "blue" as Tone };

export type FilesSidebarProps = {
  location: Location;
  onSelect: (location: Location) => void;
  /** Larger icons for touch screens. */
  iconSize: number;
};

/** Favourites, mounted volumes, the Trash and the disk usage card. */
export function FilesSidebar({ location, onSelect, iconSize }: FilesSidebarProps) {
  const trash: Location = { kind: "trash" };
  return (
    <Sidebar label={t("files.sidebar.label")} footer={<DiskUsage />}>
      <SidebarSection title={t("files.favorites")}>
        {FAVORITES.map((favorite) => {
          const look = LOOKS[favorite.path] ?? FALLBACK;
          const target: Location = { kind: "dir", path: favorite.path };
          return (
            <SidebarItem
              key={favorite.path}
              label={t(favorite.label)}
              icon={<AppIcon icon={look.icon} tone={look.tone} size={iconSize} />}
              selected={sameLocation(location, target)}
              onSelect={() => onSelect(target)}
            />
          );
        })}
      </SidebarSection>
      <VolumeItems location={location} onSelect={onSelect} iconSize={iconSize} />
      <SidebarSection>
        <SidebarItem
          label={t("files.cloud.title")}
          icon={<AppIcon icon={Cloud} tone="blue" size={iconSize} />}
          selected={location.kind === "cloud"}
          onSelect={() => onSelect({ kind: "cloud" })}
        />
        <SidebarItem
          label={t("files.links.title")}
          icon={<AppIcon icon={Link2} tone="indigo" size={iconSize} />}
          selected={location.kind === "links"}
          onSelect={() => onSelect({ kind: "links" })}
        />
        <SidebarItem
          label={t("files.trash")}
          icon={<AppIcon icon={Trash2} tone="graphite" size={iconSize} />}
          selected={location.kind === "trash"}
          onSelect={() => onSelect(trash)}
        />
      </SidebarSection>
    </Sidebar>
  );
}
