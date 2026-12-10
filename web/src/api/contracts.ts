// App-facing names for the wire types generated from the Rust DTOs.
export type { AuthUserDto as AuthUser } from "./generated/AuthUserDto";
export type { AuthStatusDto as AuthStatus } from "./generated/AuthStatusDto";
export type { CredentialsDto as Credentials } from "./generated/CredentialsDto";
export type { CpuDto as CpuMetrics } from "./generated/CpuDto";
export type { MemoryDto as MemoryMetrics } from "./generated/MemoryDto";
export type { DiskDto as DiskMetrics } from "./generated/DiskDto";
export type { NetworkDto as NetworkMetrics } from "./generated/NetworkDto";
export type { SystemMetricsDto as SystemMetrics } from "./generated/SystemMetricsDto";
export type { ProcessDto as ProcessInfo } from "./generated/ProcessDto";

export type ProcessSort = "cpu" | "memory";
export type { EntryDto as FileEntry } from "./generated/EntryDto";
export type { EntryKindDto as FileKind } from "./generated/EntryKindDto";
export type { TrashItemDto as TrashItem } from "./generated/TrashItemDto";
