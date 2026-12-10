// Mock of an app's compose editor (`/api/v1/apps/{id}/compose`): edits kept in memory, a save
// or reset starts a fake `reconfigure` job, and a check refuses files without `services:`.
import type { AppComposeDto } from "../generated/AppComposeDto";
import type { ComposeCheckDto } from "../generated/ComposeCheckDto";
import { startMockJob } from "../mockJobs";
import { failure, json, type MockRoute } from "./respond";

const edits = new Map<string, string>();

const original = (id: string) => `services:\n  ${id}:\n    image: example/${id}:1.4.2\n    restart: unless-stopped\n    ports:\n      - 8096:8096\n`;

function check(yaml: string): ComposeCheckDto {
  const errors = /^services:\s*$/m.test(yaml) ? [] : [{ error: "the compose file has no services", code: "compose_no_services", params: {} }];
  const privileged = /privileged:\s*true/.test(yaml);
  return {
    errors,
    permissions: { hostNetwork: /network_mode:\s*host/.test(yaml), privileged, hostProcesses: false, dockerSocket: yaml.includes("docker.sock"), devices: [], capabilities: [], sharedFolders: [], systemPaths: [], securityOptions: [], elevated: privileged },
  };
}

/** Answers GET, PUT and DELETE on `/compose` and POST on `/compose/check`. */
export const appComposeMock: MockRoute = (method, url, body) => {
  const match = url.pathname.match(/^\/api\/v1\/apps\/([^/]+)\/compose(\/check)?$/);
  const id = match?.[1];
  if (id === undefined) return undefined;
  const yaml = (body as { yaml?: string } | undefined)?.yaml ?? "";
  if (match?.[2]) return json(200, check(yaml));
  if (method === "PUT") {
    const [problem] = check(yaml).errors;
    if (problem) return failure(400, problem.code, problem.error);
    edits.set(id, yaml);
    return json(202, startMockJob(id, "reconfigure"));
  }
  if (method === "DELETE") {
    if (!edits.delete(id)) return failure(400, "app_compose_not_edited", "the compose file was not edited");
    return json(202, startMockJob(id, "reconfigure"));
  }
  const answer: AppComposeDto = { yaml: edits.get(id) ?? original(id), edited: edits.has(id) };
  return json(200, answer);
};
