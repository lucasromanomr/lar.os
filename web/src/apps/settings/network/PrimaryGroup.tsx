import { Route } from "@/design/icons";
import type { NetworkStatusDto } from "@/api/generated/NetworkStatusDto";
import { AppIcon, ListGroup, ListRow, Segmented } from "@/design";
import { t } from "@/i18n";
import { type PrimaryChoice, currentChoice, primaryOptions } from "./primary";

type Props = { status: NetworkStatusDto; disabled: boolean; onChoose: (iface: string | null) => void };

/** Which link carries traffic out: automatic, wired or Wi-Fi. */
export function PrimaryGroup({ status, disabled, onChoose }: Props) {
  const options = primaryOptions(status.interfaces, status.primary);
  const value = currentChoice(options, status.primary);
  const choose = (next: PrimaryChoice) => {
    if (disabled || next === value) return;
    onChoose(options.find((o) => o.value === next)?.iface ?? null);
  };
  return (
    <ListGroup anchor="settings.network.primary" footer={t("settings.network.primaryHint")}>
      <ListRow
        leading={<AppIcon icon={Route} tone="orange" size={30} />}
        title={t("settings.network.primary")}
        trailing={
          <Segmented
            label={t("settings.network.primary")}
            value={value}
            onChange={choose}
            options={options.map((o) => ({ value: o.value, label: t(`settings.network.primary.${o.value}`) }))}
          />
        }
      />
    </ListGroup>
  );
}
