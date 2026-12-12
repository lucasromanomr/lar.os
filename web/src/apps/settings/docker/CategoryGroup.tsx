import type { CleanupScopeDto } from "@/api/generated/CleanupScopeDto";
import type { DockerSpaceDto } from "@/api/generated/DockerSpaceDto";
import { AppIcon, ListGroup, ListRow, Toggle } from "@/design";
import { locale, t } from "@/i18n";
import { formatBytes } from "@/lib/format";
import { formatCount } from "../storage/format";
import { CATEGORY_ICON } from "./categoryIcons";
import { CATEGORIES, isEmptyScope, usageOf } from "./dockerLogic";

export type CategoryGroupProps = {
  space: DockerSpaceDto;
  scope: CleanupScopeDto;
  onChange: (scope: CleanupScopeDto) => void;
};

/** A switch per category, with what the rules would remove of it. */
export function CategoryGroup({ space, scope, onChange }: CategoryGroupProps) {
  const footer = isEmptyScope(scope) ? t("settings.docker.chooseOne") : scope.volumes ? t("settings.docker.volumesHint") : undefined;
  return (
    <ListGroup anchor="settings.docker.choose" title={t("settings.docker.choose")} footer={footer}>
      {CATEGORIES.map((category) => {
        const usage = usageOf(space, category);
        const name = t(`settings.docker.category.${category.usage}`);
        return (
          <ListRow key={category.usage}
            leading={<AppIcon icon={CATEGORY_ICON[category.kind]} tone={category.tone} size={30} />}
            title={name}
            subtitle={usage.reclaimableBytes > 0
              ? t("settings.docker.categoryDetail", { size: formatBytes(usage.reclaimableBytes, locale), count: formatCount(usage.reclaimableCount) })
              : t("settings.docker.categoryNone")}
            trailing={<Toggle label={name} checked={scope[category.scope]} onChange={(on) => onChange({ ...scope, [category.scope]: on })} />}
          />
        );
      })}
    </ListGroup>
  );
}
