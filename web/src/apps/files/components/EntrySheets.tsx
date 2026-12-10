import type { EntrySheet } from "../hooks/useEntryHandlers";
import { refreshShared } from "../hooks/useShared";
import { InfoDialog } from "./info/InfoDialog";
import { NetworkShareDialog } from "./network/NetworkShareDialog";
import { ShareDialog } from "./share/ShareDialog";

/** The open sheet about one item, if any. */
export function EntrySheets({ sheet, onClose }: { sheet: EntrySheet; onClose: () => void }) {
  if (!sheet) return null;
  // Sharing may have changed in the sheet: badges and the sidebar follow.
  const close = () => {
    refreshShared();
    onClose();
  };
  if (sheet.kind === "share") return <ShareDialog entry={sheet.entry} onClose={close} />;
  if (sheet.kind === "network") return <NetworkShareDialog entry={sheet.entry} onClose={close} />;
  return <InfoDialog entry={sheet.entry} onClose={close} />;
}
