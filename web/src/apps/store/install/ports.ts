// Host port choices in the install dialog: start from the server's suggestions for ports in
// use, let the user edit them, and check them before sending.
import type { PlannedPortDto } from "@/api/appJobs";

export { parsePort } from "@/lib/parsePort";

/** Store port (as text, the API's key) → chosen host port. */
export type PortChoices = Record<string, number>;

/** Pre-fills every clashing port with the server's suggestion. */
export function initialChoices(ports: readonly PlannedPortDto[]): PortChoices {
  const choices: PortChoices = {};
  for (const p of ports) if (p.inUse && p.suggestion !== null) choices[String(p.port)] = p.suggestion;
  return choices;
}

/** Problem with the choices, as a translation key, or `null` when they can be sent. */
export function choicesProblem(ports: readonly PlannedPortDto[], choices: PortChoices) {
  const finals = ports.map((p) => choices[String(p.port)] ?? p.hostPort);
  // Host ports the server reported as taken: choosing one of them again does not free anything.
  const taken = new Set(ports.filter((p) => p.inUse).map((p) => p.hostPort));
  const clash = ports.some((p, i) => (p.inUse && choices[String(p.port)] === undefined) || (choices[String(p.port)] !== undefined && taken.has(finals[i] ?? 0)));
  if (clash) return "apps.store.ports.stillInUse" as const;
  if (new Set(finals).size < new Set(ports.map((p) => p.port)).size) return "apps.store.ports.duplicate" as const;
  return null;
}

/** Only the ports that move, as the install request wants them. */
export function changedChoices(ports: readonly PlannedPortDto[], choices: PortChoices): PortChoices {
  return Object.fromEntries(Object.entries(choices).filter(([port, host]) => ports.some((p) => String(p.port) === port && p.hostPort !== host)));
}
