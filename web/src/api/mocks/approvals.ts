// Mock of `/api/v1/account/approvals`: Claude Desktop waits to uninstall an app with its
// data; an earlier restart was allowed and a reboot denied.
import type { ApprovalDto } from "../generated/ApprovalDto";
import { failure, json, type MockRoute } from "./respond";

const MINUTE = 60_000;
const at = (offset: number) => new Date(Date.now() + offset).toISOString();

const start = (): ApprovalDto[] => [
  { id: 3, tokenId: 2, tokenName: "Claude Desktop", method: "DELETE", path: "/api/v1/apps/jellyfin?deleteData=true", body: null,
    status: "pending", createdAt: at(-MINUTE), decidedAt: null },
  { id: 2, tokenId: 2, tokenName: "Claude Desktop", method: "POST", path: "/api/v1/power/restart", body: null,
    status: "denied", createdAt: at(-90 * MINUTE), decidedAt: at(-89 * MINUTE) },
  { id: 1, tokenId: 2, tokenName: "Claude Desktop", method: "PUT", path: "/api/v1/network/dns", body: "{\"mode\":\"custom\",\"servers\":[\"1.1.1.1\"]}",
    status: "used", createdAt: at(-26 * 60 * MINUTE), decidedAt: at(-26 * 60 * MINUTE) },
];

let approvals = start();

/** Test seam: back to the starting requests. */
export function resetApprovalsMock(): void {
  approvals = start();
}

function decide(id: number, allow: boolean): Response {
  const target = approvals.find((a) => a.id === id && a.status === "pending");
  if (!target) return failure(404, "not_found", "approval not found");
  const decided: ApprovalDto = { ...target, status: allow ? "approved" : "denied", decidedAt: at(0) };
  approvals = approvals.map((a) => (a.id === id ? decided : a));
  return json(200, decided);
}

/** Answers approval requests; list it before the account mock. */
export const approvalsMock: MockRoute = (method, url) => {
  const path = url.pathname;
  if (path === "/api/v1/account/approvals" && method === "GET") return json(200, approvals);
  const match = /^\/api\/v1\/account\/approvals\/(\d+)\/(approve|deny)$/.exec(path);
  if (match && method === "POST") return decide(Number(match[1]), match[2] === "approve");
  return undefined;
};
