import { useCallback, useState } from "react";
import { accountApi } from "@/api/account";
import type { SessionDto } from "@/api/generated/SessionDto";
import { AppIcon, Button, Dialog, ListGroup, ListRow } from "@/design";
import { Laptop, Smartphone, Tablet } from "@/design/icons";
import { locale, t } from "@/i18n";
import { useNow } from "@/shell/common/useNow";
import { useAction } from "../useAction";
import type { Resource } from "../useResource";
import { sessionSubtitle, sessionTitle, type Text } from "./sessionText";
import { describeAgent } from "./userAgent";

const ICONS = { phone: Smartphone, tablet: Tablet, computer: Laptop } as const;
const say = (text: Text) => t(text.key, text.vars);

/** Browsers signed in to this account: this one first, each other one with a button to sign it out. */
export function SessionsGroup({ sessions }: { sessions: Resource<SessionDto[]> }) {
  const action = useAction();
  const [askAll, setAskAll] = useState(false);
  const now = useNow(60_000).getTime();
  const drop = useCallback((id: number) => sessions.set((list) => list?.filter((s) => s.id !== id) ?? null), [sessions]);
  const revoke = (id: number) => void action.run(`revoke:${id}`, async () => {
    await accountApi.revokeSession(id);
    drop(id);
  });
  const revokeOthers = () => {
    setAskAll(false);
    void action.run("others", async () => {
      await accountApi.revokeOtherSessions();
      sessions.set((list) => list?.filter((s) => s.current) ?? null);
    });
  };
  const others = sessions.data?.filter((s) => !s.current).length ?? 0;
  const footer = action.error ?? (sessions.failed ? t("settings.account.sessions.loadFailed") : t("settings.account.sessions.hint"));
  return (
    <ListGroup anchor="settings.account.sessions" title={t("settings.account.sessions")} footer={footer}>
      {sessions.data?.map((s) => (
        <ListRow key={s.id} leading={<AppIcon icon={ICONS[describeAgent(s.userAgent).device]} tone={s.current ? "green" : "graphite"} size={30} />}
          title={say(sessionTitle(s))} subtitle={say(sessionSubtitle(s, now, locale))}
          trailing={s.current ? undefined : (
            <Button size="sm" disabled={action.busy !== null} onClick={() => revoke(s.id)}
              aria-label={t("settings.account.sessions.endOne", { name: say(sessionTitle(s)) })}>
              {t("settings.account.sessions.end")}
            </Button>
          )} />
      ))}
      {others > 1 && (
        <ListRow title={<Button variant="danger" size="sm" disabled={action.busy !== null} onClick={() => setAskAll(true)}>
          {t("settings.account.sessions.endOthers")}</Button>} />
      )}
      {askAll && (
        <Dialog open onOpenChange={(open) => !open && setAskAll(false)} title={t("settings.account.sessions.endOthers.title")}
          description={t("settings.account.sessions.endOthers.hint", { count: others })}
          actions={<>
            <Button onClick={() => setAskAll(false)}>{t("common.cancel")}</Button>
            <Button variant="danger" onClick={revokeOthers}>{t("settings.account.sessions.endOthers.confirm")}</Button>
          </>} />
      )}
    </ListGroup>
  );
}
