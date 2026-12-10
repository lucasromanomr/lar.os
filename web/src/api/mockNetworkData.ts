// Starting state of the fake network for `VITE_MOCK=1`: a Pi on Ethernet and Wi-Fi at once.

import type { NetworkInterfaceDto } from "./generated/NetworkInterfaceDto";
import type { WifiNetworkDto } from "./generated/WifiNetworkDto";

export type MockNetwork = {
  interfaces: NetworkInterfaceDto[];
  wifiEnabled: boolean;
  primary: string | null;
  networks: WifiNetworkDto[];
};

const wifi = (ssid: string, signalPercent: number, over: Partial<WifiNetworkDto> = {}): WifiNetworkDto => ({
  ssid, signalPercent, security: "wpaPersonal", frequencyMhz: 5180, band: "5GHz", known: false, inUse: false, ...over,
});

export function initialNetwork(): MockNetwork {
  return {
    wifiEnabled: true,
    primary: null,
    interfaces: [
      {
        name: "eth0", kind: "ethernet", state: "connected", mac: "d8:3a:dd:12:34:56",
        ipv4: ["192.168.8.181/24"], ipv6: ["fe80::da3a:ddff:fe12:3456/64"], gateway: "192.168.8.1",
        connection: "Wired connection 1", isPrimary: true,
      },
      {
        name: "wlan0", kind: "wifi", state: "connected", mac: "d8:3a:dd:12:34:57",
        ipv4: ["192.168.8.182/24"], ipv6: [], gateway: "192.168.8.1", connection: "Casa Romano 5G", isPrimary: false,
      },
    ],
    networks: [
      wifi("Casa Romano 5G", 82, { known: true, inUse: true }),
      wifi("Casa Romano", 74, { known: true, frequencyMhz: 2437, band: "2.4GHz" }),
      wifi("Vizinho_2G", 41, { frequencyMhz: 2462, band: "2.4GHz" }),
      wifi("NET_VIRTUA_88", 33, { security: "wpa3Personal" }),
      wifi("Cafe Aberto", 18, { security: "open", frequencyMhz: 2412, band: "2.4GHz" }),
      wifi("Office-802.1X", 52, { security: "enterprise" }),
    ],
  };
}
