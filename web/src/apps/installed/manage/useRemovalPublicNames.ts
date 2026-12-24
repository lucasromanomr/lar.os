import { appAddressesApi, cloudflareApi, routesApi } from "@/api/remoteAccess";
import { useResource } from "../../settings/useResource";
import { splitRemovalNames } from "./appPublicNames";

const readPublications = () => Promise.all([routesApi.list(), cloudflareApi.publications()] as const);

/** Reads the published and hand-made names independently so a slow Cloudflare check cannot hide either. */
export function useRemovalPublicNames(appId: string) {
  const publications = useResource(readPublications);
  const addresses = useResource(appAddressesApi.read);
  const tunnel = useResource(cloudflareApi.tunnel);
  const names = splitRemovalNames(appId, publications.data?.[0] ?? [], publications.data?.[1] ?? [], addresses.data);
  const manualUnknown = addresses.data?.handMadeKnown === false && (tunnel.data?.configured || names.published.length > 0);
  return {
    ...names,
    tunnel: tunnel.data,
    incomplete: publications.failed || addresses.failed || tunnel.failed || manualUnknown,
  };
}
