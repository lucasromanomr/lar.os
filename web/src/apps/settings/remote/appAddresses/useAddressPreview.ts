import { useEffect, useState } from "react";
import type { AppAddressExampleDto } from "@/api/generated/AppAddressExampleDto";
import { appAddressesApi } from "@/api/remoteAccess";
import { type ReadResult, readAddresses } from "./addressResource";

/** Recomputes examples locally on the server after typing pauses. */
export function useAddressPreview(hostname: string | null, zone: string | null) {
  const [answer, setAnswer] = useState<{ hostname: string; zone: string; result: ReadResult<AppAddressExampleDto[]> }>();
  useEffect(() => {
    if (!hostname || !zone) return;
    const controller = new AbortController();
    const timer = setTimeout(() => {
      void readAddresses(() => appAddressesApi.preview(hostname, zone, controller.signal)).then((result) => {
        if (!controller.signal.aborted) setAnswer({ hostname, zone, result });
      });
    }, 300);
    return () => { clearTimeout(timer); controller.abort(); };
  }, [hostname, zone]);
  return answer && answer.hostname === hostname && answer.zone === zone ? answer.result : null;
}
