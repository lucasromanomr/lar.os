/** What the Store's content panel shows. Detail pages stack on top of any of these. */
export type StoreView =
  | { kind: "discover" }
  | { kind: "directory"; category: string; query: string }
  | { kind: "all" }
  | { kind: "saved" }
  | { kind: "installed" }
  | { kind: "updates" }
  | { kind: "sources" }
  | { kind: "category"; name: string }
  | { kind: "search"; text: string };

/** Identity of a view for its entrance animation; a search keeps one while its text changes. */
export function pageKey(view: StoreView): string {
  return view.kind === "category" ? `category:${view.name}` : view.kind;
}

/** Whether two views are the same page (for the sidebar's selection). */
export function sameView(a: StoreView, b: StoreView): boolean {
  return pageKey(a) === pageKey(b);
}
