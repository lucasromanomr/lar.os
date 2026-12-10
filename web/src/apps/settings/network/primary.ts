// Choices for the primary link: automatic, or one wired / one wireless interface.

import type { NetworkInterfaceDto } from "@/api/generated/NetworkInterfaceDto";

export type PrimaryChoice = "auto" | "ethernet" | "wifi";

export type PrimaryOption = { value: PrimaryChoice; iface: string | null };

/** Only a connected interface with a gateway can carry the default route. */
function eligible(iface: NetworkInterfaceDto): boolean {
  return iface.state === "connected" && iface.gateway !== null;
}

/**
 * "Automatic" always, plus the first eligible interface of each kind. The saved choice stays
 * listed even when its interface is down, so the control still shows what is stored.
 */
export function primaryOptions(interfaces: readonly NetworkInterfaceDto[], saved: string | null): PrimaryOption[] {
  const options: PrimaryOption[] = [{ value: "auto", iface: null }];
  for (const kind of ["ethernet", "wifi"] as const) {
    const ofKind = interfaces.filter((i) => i.kind === kind);
    const pick = ofKind.find((i) => i.name === saved) ?? ofKind.find(eligible);
    if (pick) options.push({ value: kind, iface: pick.name });
  }
  return options;
}

/** Which option the saved interface name maps to; unknown names read as automatic. */
export function currentChoice(options: readonly PrimaryOption[], saved: string | null): PrimaryChoice {
  return options.find((o) => o.iface === saved)?.value ?? "auto";
}
