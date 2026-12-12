import { LayoutGrid } from "@/design/icons";
import { IconButton, Menu, type MenuItem } from "@/design";
import { t, type MessageKey } from "@/i18n";
import type { SnapZone } from "../../wm/snap";

const ZONES: { zone: SnapZone; key: MessageKey }[] = [
  { zone: "maximize", key: "window.position.fill" },
  { zone: "left", key: "window.position.left" },
  { zone: "right", key: "window.position.right" },
  { zone: "top-left", key: "window.position.topLeft" },
  { zone: "top-right", key: "window.position.topRight" },
  { zone: "bottom-left", key: "window.position.bottomLeft" },
  { zone: "bottom-right", key: "window.position.bottomRight" },
  { zone: "left-third", key: "window.position.leftThird" },
  { zone: "center-third", key: "window.position.centerThird" },
  { zone: "right-third", key: "window.position.rightThird" },
  { zone: "left-two-thirds", key: "window.position.leftTwoThirds" },
  { zone: "right-two-thirds", key: "window.position.rightTwoThirds" },
];

type Props = {
  /** The zone the window sits in, `null` when it floats. */
  zone: SnapZone | null;
  onSnap: (zone: SnapZone) => void;
  onRestore: () => void;
};

/**
 * Every snap position as a keyboard-reachable menu, so placing a window never depends on
 * dragging or on Ctrl+Option shortcuts that VoiceOver and macOS keep for themselves.
 */
export function PositionMenu({ zone, onSnap, onRestore }: Props) {
  const items: MenuItem[] = [
    ...ZONES.map(({ zone: z, key }) => ({ label: t(key), checked: zone === z, onSelect: () => onSnap(z) })),
    { kind: "separator" },
    { label: t("window.restore"), disabled: zone === null, onSelect: onRestore },
  ];
  return (
    <Menu
      align="end"
      items={items}
      trigger={
        <IconButton label={t("window.position")} size="window">
          <LayoutGrid aria-hidden="true" />
        </IconButton>
      }
    />
  );
}
