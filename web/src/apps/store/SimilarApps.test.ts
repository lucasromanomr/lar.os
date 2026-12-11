import { describe, expect, it } from "vitest";
import type { StoreAppSummaryDto } from "@/api/apps";
import { similarTo } from "./SimilarApps";

const app = (id: string, storeId = "casaos", runsHere = true) => ({ id, storeId, runsHere }) as StoreAppSummaryDto;

describe("similarTo", () => {
  it("leaves out the app itself and apps that do not run here, the store's own first", () => {
    const got = similarTo("jellyfin", [app("bigbear-emby", "bigbear"), app("jellyfin"), app("plex"), app("kodi", "casaos", false)]);
    expect(got.map((a) => a.id)).toEqual(["plex", "bigbear-emby"]);
  });

  it("shows at most six", () => {
    expect(similarTo("x", Array.from({ length: 9 }, (_, i) => app(`a${i}`)))).toHaveLength(6);
  });
});
