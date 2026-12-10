// Mock of `/api/v1/desktop/layout`: kept in memory for the page's life.
import type { DesktopLayoutDto } from "../generated/DesktopLayoutDto";
import { json, type MockRoute } from "./respond";

let layout: DesktopLayoutDto = { items: [] };

export const desktopMock: MockRoute = (method, url, body) => {
  if (url.pathname !== "/api/v1/desktop/layout") return undefined;
  if (method === "PUT") layout = body as DesktopLayoutDto;
  return json(200, layout);
};
