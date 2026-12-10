import type { EntrySheet } from "../hooks/useEntryHandlers";
import { InfoDialog } from "./info/InfoDialog";
import { NetworkShareDialog } from "./network/NetworkShareDialog";
import { ShareDialog } from "./share/ShareDialog";

/** The open sheet about one item, if any. */
export function EntrySheets({ sheet, onClose }: { sheet: EntrySheet; onClose: () => void }) {
  if (!sheet) return null;
  if (sheet.kind === "share") return <ShareDialog entry={sheet.entry} onClose={onClose} />;
  if (sheet.kind === "network") return <NetworkShareDialog entry={sheet.entry} onClose={onClose} />;
  return <InfoDialog entry={sheet.entry} onClose={onClose} />;
}
