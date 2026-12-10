import { useSyncExternalStore } from "react";
import { type PlayerSnapshot, getPlayer, subscribePlayer } from "./playerStore";

/** The player's state, updated a few times a second while a track plays. */
export function usePlayer(): PlayerSnapshot {
  return useSyncExternalStore(subscribePlayer, getPlayer, getPlayer);
}
