// Wire types for endpoints whose Rust DTOs are not generated yet.
// Replace each one with its file from ./generated once the backend track lands.

export type AuthUser = { username: string };

export type AuthStatus = { setupRequired: boolean; user: AuthUser | null };

export type Credentials = { username: string; password: string };

export type CpuMetrics = { totalPercent: number; perCorePercent: number[] };

export type MemoryMetrics = {
  totalBytes: number;
  usedBytes: number;
  swapTotalBytes: number;
  swapUsedBytes: number;
};

export type DiskMetrics = {
  mountPoint: string;
  device: string;
  fsType: string;
  totalBytes: number;
  usedBytes: number;
};

export type NetworkMetrics = { interface: string; rxBytesPerSec: number; txBytesPerSec: number };

export type SystemMetrics = {
  cpu: CpuMetrics;
  memory: MemoryMetrics;
  disks: DiskMetrics[];
  network: NetworkMetrics[];
  temperatureCelsius: number | null;
};

export type ProcessSort = "cpu" | "memory";

export type ProcessInfo = {
  pid: number;
  name: string;
  user: string;
  cpuPercent: number;
  memoryBytes: number;
  command: string;
};
