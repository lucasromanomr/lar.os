import { useRef } from "react";
import { accountApi, avatarUrl } from "@/api/account";
import type { ProfileDto } from "@/api/generated/ProfileDto";
import { Menu } from "@/design";
import { Camera } from "@/design/icons";
import { locale, t } from "@/i18n";
import type { Action } from "../useAction";
import shared from "../Settings.module.css";
import { avatarFromFile } from "./avatarImage";
import { publishProfile } from "./profileStore";
import { shownName } from "./profileText";
import { UserAvatar } from "./UserAvatar";
import styles from "./Account.module.css";

/** Big avatar with a camera button (choose or remove a photo), the name and the login name. */
export function ProfileHero({ profile, action }: { profile: ProfileDto; action: Action }) {
  const input = useRef<HTMLInputElement>(null);
  const upload = (file: File | undefined) => {
    if (!file) return;
    void action.run("avatar", async () => publishProfile(await accountApi.setAvatar(await avatarFromFile(file))));
  };
  const remove = () => void action.run("avatar", async () => publishProfile(await accountApi.removeAvatar()));
  const since = new Intl.DateTimeFormat(locale, { dateStyle: "long" }).format(new Date(profile.createdAt));
  const choose = { label: t("settings.account.photo.choose"), onSelect: () => input.current?.click() };
  const items = profile.avatarUpdatedAt ? [choose, { label: t("settings.account.photo.remove"), onSelect: remove, danger: true }] : [choose];
  return (
    <div className={shared.hero}>
      <div className={styles.photo}>
        <UserAvatar name={shownName(profile)} url={avatarUrl(profile)} size={80} />
        <Menu items={items}
          trigger={<button type="button" className={styles.photoButton} aria-label={t("settings.account.photo")} disabled={action.busy === "avatar"}>
            <Camera aria-hidden="true" />
          </button>} />
        <input ref={input} type="file" accept="image/*" hidden onChange={(e) => {
          upload(e.target.files?.[0]);
          e.target.value = "";
        }} />
      </div>
      <div className={styles.heroText}>
        <div className={`${shared.heroName} ${styles.heroName}`}>{shownName(profile)}</div>
        <div className={shared.heroLine}>{t("settings.account.signedInAs", { username: profile.username, since })}</div>
      </div>
    </div>
  );
}
