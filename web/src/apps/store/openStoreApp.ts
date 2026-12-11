// Opening the Store straight at one app's page, for the global search.
import { requestChannel } from "@/lib/requestChannel";
import { requestOpenApp } from "../openRequests";

/** Store app ids asked for from outside the Store. */
export const storeAppRequests = requestChannel<string>();

/** Opens the Store window at the page of catalog app `id`. */
export function openStoreApp(id: string): void {
  storeAppRequests.send(id);
  requestOpenApp("store");
}
