import { avatarUrl } from "@/api/account";
import { t } from "@/i18n";
import { useProfile } from "./profileStore";
import { shownName } from "./profileText";
import { UserAvatar } from "./UserAvatar";
import styles from "./Account.module.css";

/** The signed-in person at the top of Settings, like the account card of a phone's settings; opens Account. */
export function ProfileCard({ selected, onOpen }: { selected: boolean; onOpen: () => void }) {
  const profile = useProfile();
  return (
    <button type="button" className={styles.card} aria-current={selected ? "page" : undefined} onClick={onOpen}>
      <UserAvatar name={profile ? shownName(profile) : null} url={profile ? avatarUrl(profile) : null} size={44} />
      <span className={styles.cardText}>
        <span className={styles.cardName}>{profile ? shownName(profile) : t("common.loading")}</span>
        <span className={styles.cardHint}>{t("settings.account.cardHint")}</span>
      </span>
    </button>
  );
}
