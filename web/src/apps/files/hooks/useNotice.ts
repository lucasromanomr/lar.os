import { useEffect, useState } from "react";

/** A short message that clears itself after a few seconds. */
export function useNotice(timeoutMs = 4000) {
  const [notice, setNotice] = useState<string | null>(null);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), timeoutMs);
    return () => clearTimeout(timer);
  }, [notice, timeoutMs]);
  return [notice, setNotice] as const;
}
