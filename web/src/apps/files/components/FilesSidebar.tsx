import { Cloud, Trash2 } from "@/design/icons";
import { AppIcon, Sidebar, SidebarItem, SidebarSection } from "@/design";
import { isAdmin } from "@/auth/currentUser";
import { t } from "@/i18n";
import type { Location } from "../lib/history";
import type { DropInto } from "../hooks/useDropInto";
import { DiskUsage } from "./DiskUsage";
import { MemberSharedSection } from "./MemberSharedSection";
import { PlacesSection } from "./PlacesSection";
import { SharedSection } from "./SharedSection";
import { TagsSection } from "./TagsSection";
import { VolumeItems } from "./VolumeItems";

export type FilesSidebarProps = {
  location: Location;
  onSelect: (location: Location) => void;
  /** Larger icons for touch screens. */
  iconSize: number;
  /** Shows why a sidebar change was not saved. */
  onError: (text: string) => void;
  /** Where dragged items can land: the places and the Trash. */
  drop: DropInto;
};

/** Pinned folders, shared folders and links, volumes and network servers, tag colours, the Trash and the disk usage card. */
export function FilesSidebar({ location, onSelect, iconSize, onError, drop }: FilesSidebarProps) {
  const trash: Location = { kind: "trash" };
  // Members see only their home folder: shares, drives and cloud drives are the administrators'.
  const admin = isAdmin();
  return (
    <Sidebar label={t("files.sidebar.label")} footer={<DiskUsage />}>
      <PlacesSection location={location} onSelect={onSelect} iconSize={iconSize} onError={onError} drop={drop} />
      {!admin && <MemberSharedSection location={location} onSelect={onSelect} iconSize={iconSize} drop={drop} />}
      {admin && <SharedSection location={location} onSelect={onSelect} iconSize={iconSize} onError={onError} drop={drop} />}
      {admin && <VolumeItems location={location} onSelect={onSelect} iconSize={iconSize} />}
      <TagsSection location={location} onSelect={onSelect} />
      <SidebarSection>
        {admin && (
          <SidebarItem
            label={t("files.cloud.title")}
            icon={<AppIcon icon={Cloud} tone="blue" size={iconSize} />}
            selected={location.kind === "cloud"}
            onSelect={() => onSelect({ kind: "cloud" })}
          />
        )}
        <SidebarItem
          label={t("files.trash")}
          icon={<AppIcon icon={Trash2} tone="graphite" size={iconSize} />}
          selected={location.kind === "trash"}
          onSelect={() => onSelect(trash)}
          dropTarget={drop.trash}
        />
      </SidebarSection>
    </Sidebar>
  );
}
