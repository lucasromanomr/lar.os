import { TextArea } from "@/design";
import { t } from "@/i18n";
import { type HomeWidget, MAX_NOTE, type WidgetPatch } from "./widgetModel";

/** The note's text, saved as it is typed. */
export function NoteFields({ widget, onPatch }: { widget: HomeWidget; onPatch: (patch: WidgetPatch) => void }) {
  return (
    <TextArea
      label={t("home.note.text")}
      placeholder={t("home.note.placeholder")}
      value={widget.note ?? ""}
      maxLength={MAX_NOTE}
      rows={5}
      onChange={(event) => onPatch({ note: event.target.value })}
    />
  );
}
