import { useState } from "react";
import { avatarUrl } from "@/api/account";
import type { ProfileDto } from "@/api/generated/ProfileDto";
import { cx } from "@/design";
import { initials, shownName } from "./profileText";
import styles from "./Account.module.css";

/** A round profile picture, or the user's initials on the accent colour when there is none. */
export function UserAvatar({ profile, size, className }: { profile: ProfileDto | null; size: number; className?: string }) {
  const url = profile ? avatarUrl(profile) : null;
  // The URL that failed to load, so a new upload tries again.
  const [broken, setBroken] = useState<string | null>(null);
  const style = { "--avatar-size": `${size}px` } as React.CSSProperties;
  if (url && url !== broken) {
    return <img src={url} alt="" className={cx(styles.avatar, className)} style={style} onError={() => setBroken(url)} />;
  }
  return (
    <span aria-hidden="true" className={cx(styles.avatar, styles.initials, className)} style={style}>
      {profile ? initials(shownName(profile)) : ""}
    </span>
  );
}
