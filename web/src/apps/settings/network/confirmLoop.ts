// Keeps a network change alive by confirming its token until the server answers.
//
// A change to the network can drop the browser's own connection for a moment, so failed
// confirmations are retried silently every `intervalMs` until the deadline. The server's answer
// decides the outcome: 2xx keeps the change; 404 (expired, wrong token) or 409 (already rolled
// back) means the change is gone. Any other failure (no connection, proxy error, 5xx) is retried,
// and so is an attempt that takes longer than `attemptMs`: a stalled request must not use up the
// whole window while the connection may already be back.
// Nothing here undoes a change: when confirming stops, NetworkManager rolls back at the deadline.

export type ConfirmOutcome = "kept" | "undone";

export type ConfirmLoopOptions = {
  token: string;
  expiresInSeconds: number;
  /** Sends the confirmation; rejects with something carrying `status` on an HTTP error. */
  confirm: (token: string, signal: AbortSignal) => Promise<void>;
  /** Whole seconds left before the automatic rollback; called at start and once a second. */
  onTick: (secondsLeft: number) => void;
  /** Called exactly once, unless `cancel` comes first. */
  onDone: (outcome: ConfirmOutcome) => void;
  intervalMs?: number;
  /** Longest wait for one answer before the attempt is aborted and retried. */
  attemptMs?: number;
  now?: () => number;
};

export type ConfirmLoop = {
  /** "Undo now": stop confirming and let the rollback happen; `onDone("undone")` at the deadline. */
  abandon: () => void;
  /** Stops everything without calling `onDone` (the page was closed). */
  cancel: () => void;
};

/** HTTP statuses that end the loop: the change no longer exists on the server. */
const GONE = new Set([404, 409]);

function statusOf(error: unknown): number {
  if (error && typeof error === "object" && "status" in error && typeof error.status === "number") return error.status;
  return 0;
}

export function startConfirmLoop(options: ConfirmLoopOptions): ConfirmLoop {
  const { token, confirm, onTick, onDone, intervalMs = 2000, attemptMs = 5000, now = Date.now } = options;
  const deadline = now() + options.expiresInSeconds * 1000;
  let finished = false;
  let abandoned = false;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let inFlight: AbortController | undefined;

  const secondsLeft = () => Math.max(0, Math.ceil((deadline - now()) / 1000));

  const finish = (outcome: ConfirmOutcome | null) => {
    if (finished) return;
    finished = true;
    clearTimeout(retry);
    clearInterval(clock);
    inFlight?.abort();
    if (outcome) onDone(outcome);
  };

  const attempt = () => {
    if (finished || abandoned) return;
    const controller = new AbortController();
    inFlight = controller;
    const timeout = setTimeout(() => controller.abort(), attemptMs);
    confirm(token, controller.signal)
      .then(
        () => finish("kept"),
        (error: unknown) => {
          if (GONE.has(statusOf(error))) finish("undone");
          else if (!finished && !abandoned && now() < deadline) retry = setTimeout(attempt, intervalMs);
        },
      )
      .finally(() => clearTimeout(timeout));
  };

  const clock = setInterval(() => {
    const left = secondsLeft();
    onTick(left);
    if (left === 0) finish("undone");
  }, 1000);

  onTick(secondsLeft());
  attempt();

  return {
    abandon: () => {
      abandoned = true;
      clearTimeout(retry);
    },
    cancel: () => finish(null),
  };
}
