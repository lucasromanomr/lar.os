// The glyph of each cleanup category, shared by the overview, the switches and the preview.
import { Container, HardDrive, type IconComponent, Layers, Wrench } from "@/design/icons";
import type { CleanupKindDto } from "@/api/generated/CleanupKindDto";

/** Icon per category kind. */
export const CATEGORY_ICON: Record<CleanupKindDto, IconComponent> = {
  container: Container,
  image: Layers,
  volume: HardDrive,
  buildCache: Wrench,
};
