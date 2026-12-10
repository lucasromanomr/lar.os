// Pure logic of the Docker page: the categories, the default choice, the stacked bar and the
// preview grouped by category.
import type { CategoryUsageDto } from "@/api/generated/CategoryUsageDto";
import type { CleanupItemDto } from "@/api/generated/CleanupItemDto";
import type { CleanupKindDto } from "@/api/generated/CleanupKindDto";
import type { CleanupPlanDto } from "@/api/generated/CleanupPlanDto";
import type { CleanupScopeDto } from "@/api/generated/CleanupScopeDto";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import type { KeptItemDto } from "@/api/generated/KeptItemDto";
import type { Tone } from "@/design";

/** One category: its key in the usage answer, in the scope, and its kind in a plan. */
export type Category = {
  usage: "images" | "containers" | "volumes" | "buildCache";
  scope: keyof CleanupScopeDto;
  kind: CleanupKindDto;
  tone: Tone;
};

/** In the order a cleanup removes them: containers first, so their images become free. */
export const CATEGORIES: readonly Category[] = [
  { usage: "containers", scope: "stoppedContainers", kind: "container", tone: "orange" },
  { usage: "images", scope: "images", kind: "image", tone: "blue" },
  { usage: "volumes", scope: "volumes", kind: "volume", tone: "teal" },
  { usage: "buildCache", scope: "buildCache", kind: "buildCache", tone: "purple" },
];

/** Everything but volumes: a volume can hold data, so it is the owner's explicit choice. */
export function defaultScope(): CleanupScopeDto {
  return { images: true, stoppedContainers: true, buildCache: true, volumes: false };
}

/** Whether no category is switched on. */
export function isEmptyScope(scope: CleanupScopeDto): boolean {
  return !Object.values(scope).some(Boolean);
}

/** The usage of one category. */
export function usageOf(space: DockerSpaceDto, category: Category): CategoryUsageDto {
  return space[category.usage];
}

/** Bytes Docker holds in all. */
export function totalBytes(space: DockerSpaceDto): number {
  return CATEGORIES.reduce((sum, c) => sum + usageOf(space, c).sizeBytes, 0);
}

export type Segment = { category: Category; percent: number };

/**
 * Each category's share of the stacked bar, in percent. Categories that hold something get at
 * least `minPercent`, so a small one stays visible; the rest shrink to keep the sum at 100.
 */
export function barSegments(space: DockerSpaceDto, minPercent = 2): Segment[] {
  const total = totalBytes(space);
  if (total <= 0) return [];
  const raw = CATEGORIES.map((category) => ({ category, percent: (usageOf(space, category).sizeBytes / total) * 100 }))
    .filter((s) => s.percent > 0);
  const raised = raw.map((s) => ({ ...s, percent: Math.max(s.percent, minPercent) }));
  const sum = raised.reduce((acc, s) => acc + s.percent, 0);
  return raised.map((s) => ({ ...s, percent: (s.percent / sum) * 100 }));
}

/** One category of a preview: what goes, largest first, and what stays. */
export type PlanGroup = { category: Category; remove: CleanupItemDto[]; kept: KeptItemDto[]; bytes: number };

/** The plan by category, in removal order, without empty categories. */
export function groupPlan(plan: CleanupPlanDto): PlanGroup[] {
  return CATEGORIES.map((category) => {
    const remove = plan.remove.filter((i) => i.kind === category.kind).sort((a, b) => b.sizeBytes - a.sizeBytes);
    const kept = plan.kept.filter((k) => k.item.kind === category.kind);
    return { category, remove, kept, bytes: remove.reduce((sum, i) => sum + i.sizeBytes, 0) };
  }).filter((g) => g.remove.length > 0 || g.kept.length > 0);
}

/** `sha256:0123456789ab…` → `0123456789ab`; long anonymous volume names are cut the same way. */
export function shortName(name: string): string {
  const hex = name.startsWith("sha256:") ? name.slice(7) : name;
  return /^[0-9a-f]{64}$/.test(hex) ? hex.slice(0, 12) : name;
}
