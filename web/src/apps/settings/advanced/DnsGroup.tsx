import { useCallback, useState } from "react";
import { dnsApi } from "@/api/dns";
import type { DnsProviderDto } from "@/api/generated/DnsProviderDto";
import { AppIcon, Button, ListGroup, ListRow, Select, TextField } from "@/design";
import { Globe } from "@/design/icons";
import { t } from "@/i18n";
import { useAction } from "../useAction";
import { useResource } from "../useResource";
import { DNS_PROVIDER_KEYS, DNS_PROVIDERS, formatServerList, parseServerList } from "./dns";

/**
 * DNS: which servers this server asks for names. A preset or the router applies at once; "custom"
 * shows a field and applies on Save. The server tests every address first and changes nothing when
 * one does not answer, so a typo never leaves it unable to find anything.
 */
export function DnsGroup() {
  const dns = useResource(useCallback(() => dnsApi.get(), []));
  const action = useAction();
  const [draft, setDraft] = useState<{ provider: DnsProviderDto; text: string } | null>(null);
  const data = dns.data;
  const provider = draft?.provider ?? data?.provider ?? "router";
  const save = (next: DnsProviderDto, servers: string[] = []) =>
    void action.run("dns", async () => {
      dns.set(await dnsApi.set({ provider: next, servers }));
      setDraft(null);
    });
  const choose = (next: DnsProviderDto) =>
    next === "custom" ? setDraft({ provider: next, text: formatServerList(data?.provider === "custom" ? data.servers : []) }) : save(next);
  const busy = !data || action.busy !== null;
  const title = t("settings.advanced.dns.servers");
  const inUse = data?.inUse.length ? formatServerList(data.inUse) : t("settings.advanced.dns.none");
  const footer = action.error ?? (dns.failed ? t("settings.advanced.dns.loadFailed") : t("settings.advanced.dns.hint"));
  return (
    <ListGroup anchor="settings.advanced.dns" title={t("settings.advanced.dns")} footer={footer}>
      <ListRow leading={<AppIcon icon={Globe} tone="cyan" size={30} />} title={title}
        subtitle={data ? t("settings.advanced.dns.inUse", { servers: inUse }) : undefined}
        trailing={<Select label={title} hideLabel value={provider} disabled={busy} onChange={choose}
          options={DNS_PROVIDERS.map((value) => ({ value, label: t(DNS_PROVIDER_KEYS[value]) }))} />} />
      {provider === "custom" && (
        <ListRow title={<TextField label={t("settings.advanced.dns.customField")} hideLabel placeholder={t("settings.advanced.dns.customPlaceholder")}
          value={draft?.text ?? formatServerList(data?.servers ?? [])} disabled={busy}
          onChange={(e) => setDraft({ provider: "custom", text: e.target.value })} />}
          trailing={<Button disabled={busy || !draft} onClick={() => draft && save("custom", parseServerList(draft.text))}>
            {t("settings.advanced.dns.save")}
          </Button>} />
      )}
    </ListGroup>
  );
}
