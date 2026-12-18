import { useCallback } from "react";
import { accountApi } from "@/api/account";
import { ListGroup, LoadingView } from "@/design";
import { t } from "@/i18n";
import shared from "../Settings.module.css";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { NameRow } from "./NameRow";
import { useProfile } from "./profileStore";
import { ProfileHero } from "./ProfileHero";
import { SecurityGroup } from "./SecurityGroup";
import { SessionsGroup } from "./SessionsGroup";

/** Account: the signed-in person's photo and name, password, and the browsers signed in as them. */
export function AccountPage() {
  const profile = useProfile();
  const action = useAction();
  const sessions = useResource(useCallback(() => accountApi.sessions(), []));
  if (!profile) return <LoadingView label={t("common.loading")} />;
  return (
    <div className={shared.page}>
      <ProfileHero profile={profile} action={action} />
      <ListGroup anchor="settings.account.profile" title={t("settings.account.profile")} footer={action.error ?? undefined}>
        <NameRow profile={profile} action={action} />
      </ListGroup>
      {/* A new password signs out every other browser, so the list reloads. */}
      <SecurityGroup username={profile.username} onPasswordChanged={() => void sessions.reload()} />
      <SessionsGroup sessions={sessions} />
    </div>
  );
}
