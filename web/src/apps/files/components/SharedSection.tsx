import { Link2, Network, Link2Off } from "@/design/icons";
import { AppIcon, SidebarItem, SidebarSection } from "@/design";
import type { ShareDto } from "@/api/generated/ShareDto";
import { sharesApi } from "@/api/shares";
import { t } from "@/i18n";
import type { DropInto } from "../hooks/useDropInto";
import { refreshShared, useNetworkShares } from "../hooks/useShared";
import type { Location } from "../lib/history";

export type SharedSectionProps = {
  location: Location;
  onSelect: (location: Location) => void;
  iconSize: number;
  onError: (text: string) => void;
  drop?: DropInto;
};

/** "Shared": the folders shared on the network (each opens the folder) and the public links. */
export function SharedSection({ location, onSelect, iconSize, onError, drop }: SharedSectionProps) {
  const shares = useNetworkShares();
  const stop = (share: ShareDto) => void sharesApi.remove(share.id).then(refreshShared, () => onError(t("files.shared.stopFailed")));
  return (
    <SidebarSection title={t("files.shared.title")}>
      {shares.map((share) => (
        <SidebarItem
          key={share.id}
          label={share.name}
          icon={<AppIcon icon={Network} tone="blue" size={iconSize} />}
          selected={location.kind === "dir" && location.path === share.path}
          onSelect={() => onSelect({ kind: "dir", path: share.path })}
          dropTarget={drop?.folder(share.path)}
          menu={[{ label: t("files.shared.stopNetwork"), icon: <Link2Off aria-hidden="true" />, onSelect: () => stop(share) }]}
        />
      ))}
      <SidebarItem
        label={t("files.links.title")}
        icon={<AppIcon icon={Link2} tone="indigo" size={iconSize} />}
        selected={location.kind === "links"}
        onSelect={() => onSelect({ kind: "links" })}
      />
    </SidebarSection>
  );
}
