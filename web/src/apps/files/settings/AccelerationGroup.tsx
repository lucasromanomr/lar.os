import { useEffect, useState } from "react";
import { Cpu, Film } from "@/design/icons";
import { AppIcon, ListGroup, ListRow } from "@/design";
import { mediaApi, type Acceleration } from "@/api/media";
import { t } from "@/i18n";
import { accelerationLabels } from "../lib/acceleration";

/**
 * Settings > Files: what the server decodes and encodes converted videos on (GPU or
 * processor). Read-only; the server picks the hardware and falls back on its own.
 */
export function AccelerationGroup() {
  const [acc, setAcc] = useState<Acceleration | null>(null);
  useEffect(() => {
    let live = true;
    mediaApi.acceleration().then((value) => live && setAcc(value), () => undefined);
    return () => {
      live = false;
    };
  }, []);
  const labels = acc && accelerationLabels(acc);
  const checking = t("files.prefs.checking");
  return (
    <ListGroup anchor="files.prefs.acceleration" title={t("files.prefs.acceleration")} footer={t("files.prefs.acceleration.footer")}>
      <ListRow leading={<AppIcon icon={Film} tone="teal" size={30} />} title={t("files.prefs.decode")} trailing={labels?.decode ?? checking} />
      <ListRow leading={<AppIcon icon={Cpu} tone="orange" size={30} />} title={t("files.prefs.encode")} trailing={labels?.encode ?? checking} />
    </ListGroup>
  );
}
