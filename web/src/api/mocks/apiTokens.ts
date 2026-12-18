// Mock of `/api/v1/account/api-tokens`: two tokens, one for an agent that acts and one
// read-only for a dashboard; new ones get a made-up secret.
import type { ApiTokenDto } from "../generated/ApiTokenDto";
import type { ApiTokenOptionsDto } from "../generated/ApiTokenOptionsDto";
import type { CreateApiTokenDto } from "../generated/CreateApiTokenDto";
import { failure, json, type MockRoute, noContent } from "./respond";

const DAY = 86_400_000;
const at = (offset: number) => new Date(Date.now() + offset).toISOString();

const START: ApiTokenDto[] = [
  { id: 2, name: "Claude Desktop", scope: "act", simulate: false, confirmAll: false, skipApproval: false, hint: "Q7xk", createdAt: at(-3 * DAY), expiresAt: at(87 * DAY), lastUsedAt: at(-2 * 3_600_000) },
  { id: 1, name: "Home Assistant", scope: "read", simulate: false, confirmAll: false, skipApproval: false, hint: "m2Pz", createdAt: at(-40 * DAY), expiresAt: null, lastUsedAt: null },
];

let tokens = START;
let next = 3;

/** Test seam: back to the two starting tokens. */
export function resetApiTokensMock(): void {
  tokens = START;
  next = 3;
}

function create(body: CreateApiTokenDto): Response {
  const name = body.name.trim();
  if (!name) return failure(400, "api_token_name_empty", "token name is empty");
  const secret = `lar_mock${String(next).padStart(3, "0")}AbCdEfGhIjKlMnOpQrStUvWxYz0123456`;
  const token: ApiTokenDto = {
    id: next++, name, scope: body.scope, simulate: body.simulate ?? false, confirmAll: body.confirmAll ?? false, skipApproval: body.skipApproval ?? false, hint: secret.slice(-4), createdAt: at(0),
    expiresAt: body.days ? at(body.days * DAY) : null, lastUsedAt: null,
  };
  tokens = [token, ...tokens];
  return json(201, { token, secret });
}

function setOptions(id: number, body: ApiTokenOptionsDto): Response {
  const token = tokens.find((t) => t.id === id);
  if (!token) return failure(404, "not_found", "token not found");
  const changed = { ...token, ...body };
  tokens = tokens.map((t) => (t.id === id ? changed : t));
  return json(200, changed);
}

/** Answers API token requests; list it before the account mock. */
export const apiTokensMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path === "/api/v1/account/api-tokens") {
    if (method === "GET") return json(200, tokens);
    if (method === "POST") return create(body as CreateApiTokenDto);
  }
  const id = /^\/api\/v1\/account\/api-tokens\/(\d+)$/.exec(path)?.[1];
  if (id && method === "PATCH") return setOptions(Number(id), body as ApiTokenOptionsDto);
  if (id && method === "DELETE") {
    tokens = tokens.filter((t) => t.id !== Number(id));
    return noContent();
  }
  return undefined;
};
