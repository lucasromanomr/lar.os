import type { StoreAppSummaryDto } from "@/api/apps";

export type Install = {
  /** False until the server can install apps; the button then explains it is coming. */
  available: boolean;
  start: (app: StoreAppSummaryDto) => void;
};

/**
 * Where the store's "Get" button connects to installing. Installing ships with the install
 * API (apps slice 3); until then this reports it as unavailable.
 */
export function useInstall(): Install {
  return { available: false, start: () => {} };
}
