import { Cloud, HardDrive, Server, Usb, type IconComponent } from "@/design/icons";
import { AppIcon, SidebarItem, SidebarSection, type Tone } from "@/design";
import type { VolumeKind } from "@/api/volumes";
import { t } from "@/i18n";
import { useVolumes } from "../hooks/useVolumes";
import { sameLocation, type Location } from "../lib/history";

const LOOKS: Record<VolumeKind, { icon: IconComponent; tone: Tone }> = {
  usb: { icon: Usb, tone: "orange" },
  smb: { icon: Server, tone: "teal" },
  nfs: { icon: HardDrive, tone: "teal" },
  cloud: { icon: Cloud, tone: "blue" },
};

export type VolumeItemsProps = {
  location: Location;
  onSelect: (location: Location) => void;
  iconSize: number;
};

/** "Locations": USB drives and network shares. Hidden when there are none. */
export function VolumeItems({ location, onSelect, iconSize }: VolumeItemsProps) {
  const volumes = useVolumes();
  if (volumes.length === 0) return null;
  return (
    <SidebarSection title={t("files.locations")}>
      {volumes.map((volume) => {
        const target: Location = { kind: "dir", path: volume.path };
        const look = LOOKS[volume.kind];
        return (
          <SidebarItem
            key={volume.path}
            label={volume.name}
            icon={<AppIcon icon={look.icon} tone={volume.mounted ? look.tone : "graphite"} size={iconSize} />}
            selected={sameLocation(location, target)}
            trailing={volume.mounted ? undefined : t("files.volume.notMounted")}
            disabled={!volume.mounted}
            onSelect={() => onSelect(target)}
          />
        );
      })}
    </SidebarSection>
  );
}
