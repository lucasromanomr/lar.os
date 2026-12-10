// Desktop layout API: where each desktop icon sits (`/api/v1/desktop`, docs/features/desktop-icons.md).
import { request } from "./client";
import type { DesktopLayoutDto } from "./generated/DesktopLayoutDto";

export type { DesktopItemDto as DesktopItem } from "./generated/DesktopItemDto";
export type { DesktopLayoutDto as DesktopLayout } from "./generated/DesktopLayoutDto";

export const desktopApi = {
  layout: () => request<DesktopLayoutDto>("GET", "/v1/desktop/layout"),
  saveLayout: (layout: DesktopLayoutDto) => request<DesktopLayoutDto>("PUT", "/v1/desktop/layout", layout),
};
