// Address of GET /api/v1/vms/{name}/console (docs/features/virtual-machines.md): a WebSocket
// carrying a machine's VNC screen, which noVNC speaks.

/** WebSocket URL of a machine's screen for the current page, wss when the page is https. */
export function consoleUrl(location: Pick<Location, "protocol" | "host">, name: string): string {
  const scheme = location.protocol === "https:" ? "wss:" : "ws:";
  return `${scheme}//${location.host}/api/v1/vms/${encodeURIComponent(name)}/console`;
}
