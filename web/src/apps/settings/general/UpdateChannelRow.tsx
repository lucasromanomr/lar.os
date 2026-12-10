import { Sparkles } from "@/design/icons";
import type { UpdateChannelDto } from "@/api/generated/UpdateChannelDto";
import { AppIcon, ListRow, Segmented } from "@/design";
import { t } from "@/i18n";

export type UpdateChannelRowProps = {
  channel: UpdateChannelDto | undefined;
  onChange: (channel: UpdateChannelDto) => void;
};

/** Which release channel the updater follows: stable or beta. */
export function UpdateChannelRow({ channel, onChange }: UpdateChannelRowProps) {
  const options = [
    { value: "stable", label: t("settings.general.channel.stable") },
    { value: "beta", label: t("settings.general.channel.beta") },
  ] as const;
  return (
    <ListRow
      leading={<AppIcon icon={Sparkles} tone="blue" size={30} />}
      title={t("settings.general.channel")}
      trailing={channel ? <Segmented label={t("settings.general.channel")} options={options} value={channel} onChange={onChange} /> : "…"}
    />
  );
}
