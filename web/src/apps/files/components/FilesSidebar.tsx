import { Cloud, Link2, Trash2 } from "@/design/icons";
import { AppIcon, Sidebar, SidebarItem, SidebarSection } from "@/design";
import { t } from "@/i18n";
import type { Location } from "../lib/history";
import { DiskUsage } from "./DiskUsage";
import { PlacesSection } from "./PlacesSection";
import { VolumeItems } from "./VolumeItems";

export type FilesSidebarProps = {
  location: Location;
  onSelect: (location: Location) => void;
  /** Larger icons for touch screens. */
  iconSize: number;
  /** Shows why a sidebar change was not saved. */
  onError: (text: string) => void;
};

/** Pinned folders, volumes and network servers, the Trash and the disk usage card. */
export function FilesSidebar({ location, onSelect, iconSize, onError }: FilesSidebarProps) {
  const trash: Location = { kind: "trash" };
  return (
    <Sidebar label={t("files.sidebar.label")} footer={<DiskUsage />}>
      <PlacesSection location={location} onSelect={onSelect} iconSize={iconSize} onError={onError} />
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
