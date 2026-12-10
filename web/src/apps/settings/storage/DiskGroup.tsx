import { HardDrive, type IconComponent, MemoryStick, Usb } from "@/design/icons";
import type { PhysicalDiskDto } from "@/api/generated/PhysicalDiskDto";
import type { TransportDto } from "@/api/generated/TransportDto";
import { AppIcon, Badge, ListGroup, ListRow, type Tone } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { healthTone } from "./diskLogic";
import { HealthRow } from "./HealthRow";
import { PartitionRow } from "./PartitionRow";

const TRANSPORT: Record<TransportDto, { icon: IconComponent; tone: Tone }> = {
  nvme: { icon: HardDrive, tone: "indigo" },
  sata: { icon: HardDrive, tone: "graphite" },
  usb: { icon: Usb, tone: "orange" },
  sd: { icon: MemoryStick, tone: "teal" },
  other: { icon: HardDrive, tone: "graphite" },
};

export type DiskGroupProps = {
  disk: PhysicalDiskDto;
  /** Key of the running call (`check:sda`, `mount:sdb1`), to disable its button. */
  busy: string | null;
  onCheck: (disk: string) => void;
  onPartition: (partition: string, action: "mount" | "unmount") => void;
};

/** One physical disk as a card: identity and badges, health, issues and partitions. */
export function DiskGroup({ disk, busy, onCheck, onPartition }: DiskGroupProps) {
  const { icon, tone } = TRANSPORT[disk.transport];
  const status = disk.health?.status ?? "unknown";
  return (
    <ListGroup>
      <ListRow
        leading={<AppIcon icon={icon} tone={tone} size={36} />}
        title={disk.model ?? disk.name}
        subtitle={[formatBytes(disk.sizeBytes, locale), t(`settings.storage.transport.${disk.transport}`), disk.name].join(" · ")}
        trailing={
          <>
            {disk.system && <Badge tone="accent">{t("settings.storage.system")}</Badge>}
            <Badge tone={healthTone(status)} dot>{t(`settings.storage.status.${status}`)}</Badge>
          </>
        }
      />
      <HealthRow disk={disk} checking={busy === `check:${disk.name}`} onCheck={() => onCheck(disk.name)} />
      {disk.partitions.map((p) => (
        <PartitionRow key={p.name} disk={disk} partition={p} busy={busy === `part:${p.name}`} onAction={(a) => onPartition(p.name, a)} />
      ))}
    </ListGroup>
  );
}
