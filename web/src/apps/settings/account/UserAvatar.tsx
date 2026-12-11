import { useState } from "react";
import { cx } from "@/design";
import { initials } from "./profileText";
import styles from "./Account.module.css";

/**
 * A round profile picture, or the initials of `name` on the accent colour when there is no
 * picture (or it fails to load). `name` is `null` while the profile loads.
 */
export function UserAvatar({ name, url, size, className }: { name: string | null; url: string | null; size: number; className?: string }) {
  // The URL that failed to load, so a new upload tries again.
  const [broken, setBroken] = useState<string | null>(null);
  const style = { "--avatar-size": `${size}px` } as React.CSSProperties;
  if (url && url !== broken) {
    return <img src={url} alt="" className={cx(styles.avatar, className)} style={style} onError={() => setBroken(url)} />;
  }
  return (
    <span aria-hidden="true" className={cx(styles.avatar, styles.initials, className)} style={style}>
      {name === null ? "" : initials(name)}
    </span>
  );
}
