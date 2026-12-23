import { useCallback } from "react";
import { isAdmin } from "@/auth/currentUser";
import { useAppsOverview } from "@/lib/appJobs/useAppsOverview";
import { useResource } from "../../useResource";
import { ApiError } from "@/api/client";
import { apiErrorText } from "@/api/errorKey";
import { t } from "@/i18n";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { addressConnectionErrorKey } from "./addressErrors";

export type ReadResult<T> = { value: T; error: null; code?: never } | { value: null; error: string; code?: string };

/** Keep rule parameters on read errors, as well as on mutations. */
export async function readAddresses<T>(read: () => Promise<T>): Promise<ReadResult<T>> {
  try {
    return { value: await read(), error: null };
  } catch (error) {
    const code = error instanceof ApiError ? error.code : undefined;
    const connection = addressConnectionErrorKey(code);
    return { value: null, error: connection ? t(connection) : apiErrorText(error, {}, "settings.error.generic"), code };
  }
}

export function readAddressState(): Promise<ReadResult<AppAddressesDto>> {
  return readAddresses(appAddressesApi.read);
}


/** Reads the same administrative list in Settings, app details and install results. */
export function useAppAddresses(visible = true) {
  const { version } = useAppsOverview();
  const request = isAdmin() && visible ? version : null;
  // The read follows the shared inventory version after installs and address changes.
  const resource = useResource(useCallback(() => request === null ? Promise.resolve(null) : readAddressState(), [request]));
  return request === null ? { ...resource, data: null } : resource;
}
