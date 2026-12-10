import { useCallback, useState } from "react";
import { shareLinksApi, type ShareLink } from "@/api/shareLinks";
import { errorText } from "../lib/messages";
import { useListing } from "./useListing";

/** The owner's links and revoking one (after the view's confirmation). */
export function useShareLinks(setNotice: (text: string) => void) {
  const listing = useListing<ShareLink>("share-links", shareLinksApi.list);
  const [confirm, setConfirm] = useState<ShareLink | null>(null);
  const { reload } = listing;

  const revoke = useCallback(
    (link: ShareLink) => {
      shareLinksApi.revoke(link.id).then(reload, (error: unknown) => {
        setNotice(errorText(error));
        reload();
      });
    },
    [reload, setNotice],
  );

  return { listing, confirm, setConfirm, revoke };
}
