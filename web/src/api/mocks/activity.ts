// Mock of `/api/v1/activity`: a few recent changes.
import type { ActivityPageDto } from "../generated/ActivityPageDto";
import { json, type MockRoute } from "./respond";

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString().replace(/\.\d+Z$/, "Z");

const page: ActivityPageDto = {
  items: [
    { id: 5, at: ago(2), user: "lucas", method: "POST", path: "/api/v1/apps/immich/restart", status: 204, address: "192.168.8.20" },
    { id: 4, at: ago(30), user: "lucas", method: "PATCH", path: "/api/v1/settings", status: 200, address: "100.101.102.5" },
    { id: 3, at: ago(90), user: "ana", method: "DELETE", path: "/api/v1/files/Fotos%202023/rascunho.jpg", status: 204, address: "192.168.8.31" },
    { id: 2, at: ago(60 * 5), user: "lucas", method: "POST", path: "/api/v1/automations", status: 201, address: "192.168.8.20" },
    { id: 1, at: ago(60 * 26), user: "lucas", method: "PUT", path: "/api/v1/ssh", status: 200, address: "192.168.8.20" },
  ],
  next: null,
};

/** Answers the activity route with a fixed page. */
export const activityMock: MockRoute = (method, url) =>
  method === "GET" && url.pathname === "/api/v1/activity" ? json(200, page) : undefined;
