import { useCallback, useEffect, useRef, useState } from "react";
import type { ApprovalDto } from "@/api/generated/ApprovalDto";
import { approvalsApi } from "@/api/approvals";

/** How often the list is asked for again while the page is visible. */
const POLL_MS = 5_000;

/** One's latest approval requests and the way to answer one. */
export type ApprovalsModel = {
  list: ApprovalDto[] | null;
  /** Allows or denies a pending request; resolves to `false` when it failed. */
  decide: (id: number, allow: boolean) => Promise<boolean>;
};

/**
 * Loads the signed-in user's approval requests and asks again every 5 s while the page is
 * visible, so a token's request shows up while its agent is still waiting.
 */
// shortcut: polling, not a stream; one small query every 5 s per open LarOS tab.
export function useApprovals(): ApprovalsModel {
  const [list, setList] = useState<ApprovalDto[] | null>(null);
  const ticket = useRef(0);
  const refresh = useCallback(() => {
    const mine = ++ticket.current;
    approvalsApi.list().then(
      (next) => mine === ticket.current && setList(next),
      () => {
        // Offline or signed out: keep what is shown; the next poll tries again.
      },
    );
  }, []);
  useEffect(() => {
    refresh();
    const timer = setInterval(() => document.visibilityState === "visible" && refresh(), POLL_MS);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [refresh]);
  const decide = useCallback(async (id: number, allow: boolean) => {
    ticket.current++;
    try {
      const decided = await (allow ? approvalsApi.approve(id) : approvalsApi.deny(id));
      setList((all) => all?.map((a) => (a.id === id ? decided : a)) ?? null);
      return true;
    } catch {
      refresh();
      return false;
    }
  }, [refresh]);
  return { list, decide };
}
