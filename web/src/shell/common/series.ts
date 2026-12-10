import type { SystemMetrics } from "@/api/contracts";

/** Total bytes per second received across all interfaces. */
export const rxOf = (m: SystemMetrics) => m.network.reduce((sum, n) => sum + n.rxBytesPerSec, 0);
/** Total bytes per second sent across all interfaces. */
export const txOf = (m: SystemMetrics) => m.network.reduce((sum, n) => sum + n.txBytesPerSec, 0);
