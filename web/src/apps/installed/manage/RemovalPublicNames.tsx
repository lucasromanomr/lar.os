import { ListGroup, ListRow } from "@/design";
import { t } from "@/i18n";
import { removalNameDetail } from "./appPublicNames";
import { useRemovalPublicNames } from "./useRemovalPublicNames";

/** Shows known public names without holding up the uninstall action. */
export function RemovalPublicNames({ appId }: { appId: string }) {
  const { published, handMade, tunnel, incomplete } = useRemovalPublicNames(appId);
  return (
    <>
      {published.length > 0 && <ListGroup title={t("installed.removeDialog.publications")}>
        {published.map((name) => {
          const detail = removalNameDetail(name, tunnel);
          return <ListRow multiline key={name.id} title={name.hostname} subtitle={detail && t(detail)} />;
        })}
      </ListGroup>}
      {handMade.length > 0 && <ListGroup title={t("installed.removeDialog.handMade")}>
        {handMade.map((name) => <ListRow multiline key={name} title={name} />)}
      </ListGroup>}
      {incomplete && <p role="status">{t("installed.removeDialog.namesIncomplete")}</p>}
    </>
  );
}
