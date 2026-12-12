import { AppIcon, ListGroup, ListRow } from "@/design";
import { Sparkles } from "@/design/icons";
import { t } from "@/i18n";
import { CopyButton } from "./CopyButton";
import { mcpUrl } from "./tokenText";

/** Where AI agents connect (MCP), with the address to copy. */
export function McpGroup() {
  const url = mcpUrl(window.location.origin);
  return (
    <ListGroup anchor="settings.api.mcp" title={t("settings.api.mcp")} footer={t("settings.api.mcp.hint")}>
      <ListRow leading={<AppIcon icon={Sparkles} tone="purple" size={30} />} title={t("settings.api.mcp.address")} subtitle={url}
        trailing={<CopyButton text={url} label={t("settings.api.mcp.copy")} />} />
    </ListGroup>
  );
}
