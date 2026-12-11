# Terminal

## Goal
Give Lucas a shell on the server itself inside the web interface, without needing SSH. The browser's terminal window (xterm.js) talks to the server over a WebSocket; on the other side there is a real shell running in a pseudoterminal (PTY).

## How it works
- `GET /api/v1/terminal/ws?cols=<n>&rows=<n>` opens the WebSocket. Before accepting the connection, the server checks the requested size and whether a slot is still free; only then does it start the shell.
- The shell runs as the same user as the server (root on the Pi). Program: `$SHELL`; if unset, `/bin/bash`; if that does not exist, `/bin/sh`. Initial directory: `$HOME`, or `/`. Variable `TERM=xterm-256color`.
- Size: 10 to 500 columns and 5 to 200 rows. Without parameters, 80×24. Out of range, or text that is not a number, the response is 400 with `code: "invalid"`, without opening the WebSocket.
- At most 8 terminals open at the same time across the whole server. The ninth gets 409 with `code: "conflict"`. The slot is released as soon as the session ends, for any reason.

## Protocol
- **Binary frames** carry raw bytes in both directions: from the browser to the shell's input and from the PTY's output to the browser. The server neither interprets nor converts text.
- **Text frames** from the browser are JSON control messages. Today there is one:
  - `{ "type": "resize", "cols": 120, "rows": 40 }` changes the PTY size (same ranges as above; an invalid size or unknown JSON is ignored).
- When the shell ends (the user typed `exit`, for example), the server sends the rest of the output, then a text frame `{ "type": "exit", "code": 0 }`, and closes the WebSocket. `code` is `null` when the shell was killed by a signal.
- When the browser closes the WebSocket (or the connection drops), the server terminates the shell and reaps the process: no zombie processes, forgotten threads or descriptors.
- PTY launches take turns until the parent closes the slave, so a new shell cannot inherit another session's slave and get caught by its cleanup. A signal that interrupts a PTY read is retried. On Linux, the cleanup tests wait for both reader closure and the process's exit state because these can become visible at different times.

## Rules and edge cases
- The route sits behind the login session like all of `/api/v1`; the cookie is checked on the upgrade request.
- The upgrade is also refused with 403 `forbidden` when the browser's `Origin` does not name the host and port the request was sent to (`Host`, or `X-Forwarded-Host` from a proxy in front of LarOS). Browsers send the session cookie on a WebSocket opened by any page, CORS does not cover WebSockets and `SameSite` treats another port of the same host as the same site; without this check a page served on another port could run commands as root. A request without `Origin` (not a browser) is accepted.
- Input and output flow independently. If the program stops reading its input, the output keeps flowing and closing the browser still ends the session; input waiting for the program is capped at 1 MiB, counted from the moment it arrives until it is written to the terminal (each queued chunk also counts a small fixed overhead), and past that the session ends. If the shell can no longer take input, the server keeps reading the socket so a closed browser still ends the session.
- After the terminal closes, the server keeps watching the WebSocket while it waits for the exit code: a program that closed its terminal but keeps running (`exec sleep 600 </dev/null >/dev/null 2>&1`) still ends when the browser leaves.
- When the session ends, because the shell exited or the browser left, everything the terminal started ends with it: every process in the shell's session and every process that still holds the terminal device open (a background job such as `sleep 600 &`, a `nohup` job, a program that moved to a session of its own with `setsid` but kept the terminal as output). They get `SIGHUP`, the normal "the terminal closed" signal, and whatever is still running one second later gets `SIGKILL`. Unlike SSH, a job left behind never keeps the session, or the thread reading the terminal, alive. To keep something running after the terminal closes, start it as an app or a scheduled task.
- Invalid control messages do not bring the session down.
