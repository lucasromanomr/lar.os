import type { EntrySheet } from "../hooks/useEntryHandlers";
import { refreshShared } from "../hooks/useShared";
import type { EntryHandlers } from "./entryMenu";
import { FileVersionsSheet } from "./versions/FileVersionsSheet";
import { InfoDialog } from "./info/InfoDialog";
import { OpenWith } from "./openWith/OpenWith";
import { NetworkShareDialog } from "./network/NetworkShareDialog";
import { ShareDialog } from "./share/ShareDialog";

/** The open sheet about one item, if any. */
export function EntrySheets({ sheet, handlers, onClose, onSaved }: { sheet: EntrySheet; handlers: EntryHandlers; onClose: () => void; onSaved?: () => void }) {
  if (!sheet) return null;
  // Sharing may have changed in the sheet: badges and the sidebar follow.
  const close = () => {
    refreshShared();
    onClose();
  };
  const { entry } = sheet;
  if (sheet.kind === "openWith" || sheet.kind === "text" || sheet.kind === "pdf") {
    return (
      <OpenWith key={entry.path} entry={entry} initial={sheet.kind === "openWith" ? undefined : sheet.kind} onClose={onClose} onSaved={onSaved}
        onDownload={() => handlers.onDownload([entry])} onShare={() => handlers.onShare(entry)} onInfo={() => handlers.onInfo(entry)} />
    );
  }
  if (sheet.kind === "versions") return <FileVersionsSheet key={entry.path} entry={entry} onClose={onClose} />;
  if (sheet.kind === "share") return <ShareDialog entry={sheet.entry} onClose={close} />;
  if (sheet.kind === "network") return <NetworkShareDialog entry={sheet.entry} onClose={close} />;
  return <InfoDialog entry={sheet.entry} onClose={close} />;
}
