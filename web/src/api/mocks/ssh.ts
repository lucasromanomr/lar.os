// Mock of `/api/v1/ssh`: SSH on, open to every network, the server on a tailnet.
import type { SshAccessDto } from "../generated/SshAccessDto";
import type { SshSettingsDto } from "../generated/SshSettingsDto";
import { failure, json, type MockRoute } from "./respond";

let ssh: SshAccessDto = {
  installed: true, enabled: true, running: true, enabledAtBoot: true, tailnetOnly: false, tailnetConnected: true,
};

/** Answers SSH requests. */
export const sshMock: MockRoute = (method, url, body) => {
  if (url.pathname !== "/api/v1/ssh") return undefined;
  if (method === "GET") return json(200, ssh);
  if (method !== "PUT") return undefined;
  const wanted = body as SshSettingsDto;
  if (wanted.tailnetOnly && !ssh.tailnetOnly && !ssh.tailnetConnected) {
    return failure(409, "ssh_tailnet_not_connected", "connect this server to Tailscale first");
  }
  const { enabled, tailnetOnly } = wanted;
  ssh = { ...ssh, enabled, running: enabled, enabledAtBoot: enabled, tailnetOnly };
  return json(200, ssh);
};
