import type { Tone } from "@/design";

/** The tag colours, in the order Finder shows them. Mirrors `TagColor` on the server. */
export const TAG_COLORS = ["red", "orange", "yellow", "green", "blue", "purple", "gray"] as const;
export type TagColor = (typeof TAG_COLORS)[number];

/** The design-system tone that paints each colour. */
export const TAG_TONE: Record<TagColor, Tone> = {
  red: "red", orange: "orange", yellow: "yellow", green: "green", blue: "blue", purple: "purple", gray: "graphite",
};

/** Keeps known colours only, in display order without repeats. */
export function normalizeTags(names: readonly string[]): TagColor[] {
  return TAG_COLORS.filter((c) => names.includes(c));
}

/** The tags after switching one colour on or off. */
export function toggleTag(tags: readonly TagColor[], color: TagColor): TagColor[] {
  return normalizeTags(tags.includes(color) ? tags.filter((c) => c !== color) : [...tags, color]);
}

/** The colour every item of a selection shares, `mixed` when only some have it. */
export function tagState(groups: ReadonlyArray<readonly TagColor[]>, color: TagColor): "on" | "off" | "mixed" {
  const count = groups.filter((tags) => tags.includes(color)).length;
  return count === 0 ? "off" : count === groups.length ? "on" : "mixed";
}
