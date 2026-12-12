// Store only catalog identities. Screenshots, names and installation state come from the live Store.
import { createContext, type ReactNode, useContext, useEffect, useState } from "react";
import type { StoreAppSummaryDto } from "@/api/apps";
import { currentUsername } from "@/auth/currentUser";

type Recipe = Pick<StoreAppSummaryDto, "id" | "storeId">;
type Saved = { items: Recipe[]; temporary: boolean; toggle: (app: Recipe) => void };

const SavedContext = createContext<Saved>({ items: [], temporary: false, toggle: () => {} });

/** Compare both identifiers even if a new catalog reuses an old app id. */
export function sameRecipe(a: Recipe, b: Recipe) {
  return a.id === b.id && a.storeId === b.storeId;
}

function read(key: string): Recipe[] {
  try {
    const data: unknown = JSON.parse(localStorage.getItem(key) ?? "[]");
    if (!Array.isArray(data)) return [];
    const valid = new Map<string, Recipe>();
    for (const item of data) {
      if (typeof item?.id === "string" && typeof item.storeId === "string" && item.id && item.storeId) {
        valid.set(item.storeId + ":" + item.id, { id: item.id, storeId: item.storeId });
      }
    }
    return [...valid.values()];
  } catch {
    return [];
  }
}

/** Keep private browsing fallback state inside the current account's Store. */
export function SavedApps({ children }: { children: ReactNode }) {
  const name = "lar.store.saved.v1:" + encodeURIComponent(currentUsername() ?? "");
  return <AccountList key={name} name={name}>{children}</AccountList>;
}

function AccountList({ name, children }: { name: string; children: ReactNode }) {
  const [items, setItems] = useState(() => read(name));
  const [temporary, setTemporary] = useState(false);
  useEffect(() => {
    const sync = (event: StorageEvent) => {
      if (event.key === name || event.key === null) {
        setItems(read(name));
        setTemporary(false);
      }
    };
    window.addEventListener("storage", sync);
    return () => window.removeEventListener("storage", sync);
  }, [name]);

  function toggle({ id, storeId }: Recipe) {
    const recipe = { id, storeId };
    const rest = items.filter((app) => !sameRecipe(app, recipe));
    const next = rest.length === items.length ? [recipe, ...items] : rest;
    setItems(next);
    try {
      if (next.length) localStorage.setItem(name, JSON.stringify(next));
      else localStorage.removeItem(name);
      setTemporary(false);
    } catch {
      setTemporary(true);
    }
  }
  return <SavedContext value={{ items, temporary, toggle }}>{children}</SavedContext>;
}

/** The current account's list in descending save order. */
export function useSavedApps() {
  return useContext(SavedContext);
}
