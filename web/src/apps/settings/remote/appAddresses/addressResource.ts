import { ApiError } from "@/api/client";
import { apiErrorText } from "@/api/errorKey";
import type { AppAddressesDto } from "@/api/generated/AppAddressesDto";
import { appAddressesApi } from "@/api/remoteAccess";

export type ReadResult<T> = { value: T; error: null; code?: never } | { value: null; error: string; code?: string };

/** Keep rule parameters on read errors, as well as on mutations. */
export async function readAddresses<T>(read: () => Promise<T>): Promise<ReadResult<T>> {
  try {
    return { value: await read(), error: null };
  } catch (error) {
    return { value: null, error: apiErrorText(error, {}, "settings.error.generic"), ...(error instanceof ApiError && { code: error.code }) };
  }
}

export function readAddressState(): Promise<ReadResult<AppAddressesDto>> {
  return readAddresses(appAddressesApi.read);
}
