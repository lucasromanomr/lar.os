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

## Rules and edge cases
- The route sits behind the login session like all of `/api/v1`; the cookie is checked on the upgrade request.
- A background process still attached to the terminal after `exit` keeps the session open until it ends (same behaviour as SSH).
- Terminating the shell sends `SIGHUP`, the normal "the terminal closed" signal. A program that ignores that signal survives the session; if this shows up in practice, `SIGKILL` will be sent after a timeout.
- Invalid control messages do not bring the session down.
