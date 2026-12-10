/** What the Store's content panel shows. Detail pages stack on top of any of these. */
export type StoreView = { kind: "discover" } | { kind: "category"; name: string } | { kind: "search"; text: string };
