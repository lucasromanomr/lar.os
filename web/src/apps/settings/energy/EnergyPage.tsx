import { useState } from "react";
import type { EnergyRange } from "@/api/power";
import shared from "../Settings.module.css";
import { NowGroup } from "./NowGroup";
import { PowerGroup } from "./PowerGroup";
import { ScheduleGroup } from "./ScheduleGroup";
import { TariffGroup } from "./TariffGroup";
import { UsageGroup } from "./UsageGroup";
import { UpsGroup } from "./ups/UpsGroup";
import { WolGroup } from "./WolGroup";

/** Energy: current draw, usage and cost over time, tariff, power actions, the UPS, schedule and Wake-on-LAN. */
export function EnergyPage() {
  const [range, setRange] = useState<EnergyRange>("day");
  // A new tariff re-prices the past: remounting the usage group queries it again.
  const [tariffVersion, setTariffVersion] = useState(0);
  return (
    <div className={shared.page}>
      <NowGroup />
      <UsageGroup key={tariffVersion} range={range} onRange={setRange} />
      <TariffGroup onSaved={() => setTariffVersion((v) => v + 1)} />
      <PowerGroup />
      <UpsGroup />
      <ScheduleGroup />
      <WolGroup />
    </div>
  );
}
