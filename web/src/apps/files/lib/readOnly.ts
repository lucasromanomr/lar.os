// Folders shared read only: the server refuses every change, so the UI does not offer one.
import type { EntryHandlers } from "../components/entryMenu";

const nothing = () => undefined;

/** The handlers of a read-only folder: menus drop the changes, shortcuts that change do nothing. */
export function readOnlyHandlers(handlers: EntryHandlers): EntryHandlers {
  return { ...handlers, readOnly: true, onRename: nothing, onTrash: nothing, onCut: nothing, onDuplicate: nothing, onCompress: nothing, onExtract: nothing, onTags: nothing, onPasteInto: undefined };
}
