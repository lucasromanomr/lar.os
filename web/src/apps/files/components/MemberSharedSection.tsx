import { FolderShared } from "@/design/icons";
import { AppIcon, SidebarItem, SidebarSection } from "@/design";
import { spaceRoot } from "@/api/spaces";
import { t } from "@/i18n";
import type { DropInto } from "../hooks/useDropInto";
import { useMemberSpaces } from "../hooks/useMemberSpaces";
import type { Location } from "../lib/history";

export type MemberSharedSectionProps = {
  location: Location;
  onSelect: (location: Location) => void;
  iconSize: number;
  drop?: DropInto;
};

/** "Shared with me": the folders an administrator shared with this member. Hidden when none. */
export function MemberSharedSection({ location, onSelect, iconSize, drop }: MemberSharedSectionProps) {
  const folders = useMemberSpaces();
  if (folders.length === 0) return null;
  return (
    <SidebarSection title={t("files.sharedWithMe.title")}>
      {folders.map((folder) => {
        const path = spaceRoot(folder.id);
        return (
          <SidebarItem
            key={folder.id}
            label={folder.writable ? folder.name : t("files.sharedWithMe.readOnly", { name: folder.name })}
            icon={<AppIcon icon={FolderShared} tone="teal" size={iconSize} />}
            selected={location.kind === "dir" && location.path === path}
            onSelect={() => onSelect({ kind: "dir", path })}
            dropTarget={folder.writable ? drop?.folder(path) : undefined}
          />
        );
      })}
    </SidebarSection>
  );
}
