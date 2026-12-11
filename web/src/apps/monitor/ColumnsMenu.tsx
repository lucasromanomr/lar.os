import { IconButton, Menu } from "@/design";
import { Columns } from "@/design/icons";
import { t } from "@/i18n";
import { toggleColumn } from "./columns";

type ColumnsMenuProps<T extends string> = {
  /** Every optional column, in table order. */
  all: readonly T[];
  shown: readonly T[];
  labelOf: (id: T) => string;
  onChange: (shown: readonly T[]) => void;
};

/** Button with a checklist of a table's optional columns; it stays open while ticking. */
export function ColumnsMenu<T extends string>({ all, shown, labelOf, onChange }: ColumnsMenuProps<T>) {
  return (
    <Menu
      align="end"
      trigger={
        <IconButton label={t("monitor.columns")} variant="ghost">
          <Columns aria-hidden="true" />
        </IconButton>
      }
      items={all.map((id) => ({
        label: labelOf(id),
        checked: shown.includes(id),
        keepOpen: true,
        onSelect: () => onChange(toggleColumn(all, shown, id)),
      }))}
    />
  );
}
