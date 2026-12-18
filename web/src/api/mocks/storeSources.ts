// Mock of `/api/v1/store/sources`: the built-in CasaOS store, Big Bear, plus whatever is added. Adding
// refuses http:// addresses and any address containing "fail", like an unreadable store.
import type { StoreSourceDto } from "../generated/StoreSourceDto";
import { failure, json, noContent, type MockRoute } from "./respond";

const BUILTIN: StoreSourceDto = { id: "casaos", name: "Community", url: "https://github.com/IceWhaleTech/CasaOS-AppStore/releases/latest/download/main.zip", kind: "casaos", enabled: true, builtin: true, appCount: 10 };
const BIG_BEAR: StoreSourceDto = { id: "bigbear", name: "Big Bear", url: "https://github.com/bigbeartechworld/big-bear-casaos/archive/refs/heads/master.zip", kind: "casaos", enabled: true, builtin: false, appCount: 2 };
let sources: StoreSourceDto[] = [BUILTIN, BIG_BEAR];

function add(body: unknown): Response {
  const { name = "", url = "" } = (body ?? {}) as { name?: string; url?: string };
  if (!name.trim()) return failure(400, "store_source_name_invalid", "bad name");
  if (!url.startsWith("https://")) return failure(400, "store_source_url_invalid", "bad url");
  if (sources.some((s) => s.url === url)) return failure(409, "store_source_exists", "exists");
  if (url.includes("fail")) return failure(400, "store_source_unreachable", "unreadable");
  const id = name.toLowerCase().replace(/[^a-z0-9]/g, "").slice(0, 14) || "store";
  const source: StoreSourceDto = { id, name: name.trim(), url, kind: "casaos", enabled: true, builtin: false, appCount: 37 };
  sources = [...sources, source];
  return json(201, source);
}

/** Answers the four source routes. */
export const storeSourcesMock: MockRoute = (method, url, body) => {
  const path = url.pathname;
  if (path === "/api/v1/store/sources") return method === "POST" ? add(body) : json(200, sources);
  const one = path.match(/^\/api\/v1\/store\/sources\/([^/]+)$/)?.[1];
  if (!one) return undefined;
  if (method === "DELETE") {
    if (one === BUILTIN.id) return failure(409, "store_source_builtin", "built-in");
    sources = sources.filter((s) => s.id !== one);
    return noContent();
  }
  const enabled = (body as { enabled?: boolean } | null)?.enabled ?? true;
  sources = sources.map((s) => (s.id === one ? { ...s, enabled } : s));
  return noContent();
};
