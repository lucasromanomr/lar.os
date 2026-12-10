import { Link2, Network } from "@/design/icons";
import { useShareMark } from "../hooks/useShared";
import { sharingText } from "../lib/infoText";
import styles from "./ShareBadge.module.css";

export type ShareBadgeProps = {
  path: string;
  /** `overlay` sits on the corner of a big icon; `inline` follows a name in the list. */
  placement: "overlay" | "inline";
};

/** Small marks telling that an item is shared on the network and/or by a public link. */
export function ShareBadge({ path, placement }: ShareBadgeProps) {
  const mark = useShareMark(path);
  if (!mark) return null;
  const label = sharingText(mark);
  return (
    <span className={styles[placement]} title={label}>
      {mark.network && <Network className={styles.mark} data-tone="blue" aria-hidden="true" />}
      {mark.links > 0 && <Link2 className={styles.mark} data-tone="indigo" aria-hidden="true" />}
      <span className="sr-only">{label}</span>
    </span>
  );
}
