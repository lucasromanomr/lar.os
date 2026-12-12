import { EthernetPort, Network, Wifi } from "@/design/icons";
import type { IconComponent } from "@/design/icons";
import type { InterfaceKindDto } from "@/api/generated/InterfaceKindDto";
import type { LinkStateDto } from "@/api/generated/LinkStateDto";
import type { NetworkInterfaceDto } from "@/api/generated/NetworkInterfaceDto";
import { AppIcon, Badge, type BadgeTone, ListGroup, ListRow, type Tone } from "@/design";
import { t } from "@/i18n";
import styles from "./Network.module.css";

const KIND: Record<InterfaceKindDto, { icon: IconComponent; tone: Tone }> = {
  ethernet: { icon: EthernetPort, tone: "green" },
  wifi: { icon: Wifi, tone: "blue" },
  other: { icon: Network, tone: "graphite" },
};

const STATE_TONE: Record<LinkStateDto, BadgeTone> = {
  connected: "success",
  connecting: "warning",
  disconnected: "neutral",
  unavailable: "neutral",
  unmanaged: "neutral",
};

function details(iface: NetworkInterfaceDto): string {
  const parts = [iface.ipv4[0], iface.gateway && t("settings.network.gateway", { address: iface.gateway }), iface.connection];
  return parts.filter(Boolean).join(" · ");
}

/** Every network adapter with its state, address and gateway; the primary one is marked. */
export function ConnectionsGroup({ interfaces }: { interfaces: readonly NetworkInterfaceDto[] }) {
  return (
    <ListGroup anchor="settings.network.connections" title={t("settings.network.connections")}>
      {interfaces.map((iface) => {
        const kind = KIND[iface.kind];
        return (
          <ListRow
            key={iface.name}
            leading={<AppIcon icon={kind.icon} tone={iface.state === "connected" ? kind.tone : "graphite"} size={30} />}
            title={`${t(`settings.network.kind.${iface.kind}`)} (${iface.name})`}
            subtitle={details(iface) || undefined}
            trailing={
              <span className={styles.trailing}>
                {iface.isPrimary && <Badge tone="accent">{t("settings.network.primaryBadge")}</Badge>}
                <Badge tone={STATE_TONE[iface.state]} dot>{t(`settings.network.state.${iface.state}`)}</Badge>
              </span>
            }
          />
        );
      })}
    </ListGroup>
  );
}
