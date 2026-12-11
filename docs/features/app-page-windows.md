# Opening an app's page in a window

## Goal
An installed app's web page can open inside a LarOS window instead of a browser tab, so it
sits next to the other windows, snaps, minimises to the Dock and shows in Mission Control.

## Behaviour
- The context menu of an installed app (desktop icon, iPhone/iPad home tile, Apps list; right
  click or long press) has **Open in Window** right under **Open**. It is disabled when the app
  has no web page.
- **Always Open in a Window** (app settings, Runtime section; `openInWindow` in the app's settings,
  saved on the server and sent with every app in `GET /api/v1/apps`) makes the app's normal
  open (double click, tap, Dock, **Open**) use a window. The menu then offers **Open in New Tab**
  instead of **Open in Window**. Changing it never restarts the app.
- The window is `web:<appId>`: its title is the app's own name, its icon the app's logo. It
  remembers its size and place like any other window. On handheld it opens full screen.
- The page is shown in an iframe sandboxed with `allow-same-origin allow-scripts allow-forms
  allow-modals allow-popups allow-popups-to-escape-sandbox allow-downloads allow-pointer-lock
  allow-presentation allow-top-navigation-by-user-activation`: the app keeps its own origin
  and features, but cannot take the whole LarOS tab away without a click.

## Framing check
Many apps forbid being framed (`X-Frame-Options`, `Content-Security-Policy: frame-ancestors`).
The browser does not tell the page why a frame stayed blank, so the server asks:

`GET /api/v1/apps/{id}/framing` → `{ "framing": "allowed" | "blocked" | "noPage" | "unreachable" }`

- The server requests the app's page from `127.0.0.1:<webPort><webPath>` (following up to five
  redirects, certificates not checked, 4 s timeout) and reads only the headers.
- `frame-ancestors`, when present, wins over `X-Frame-Options` (as in browsers). `'none'` or only
  `'self'` blocks. `X-Frame-Options: DENY` or `SAMEORIGIN` blocks: LarOS runs on another port, so
  for the browser it is another origin.
- A list naming other hosts counts as allowed even if LarOS is not on it (a known shortcut: the
  browser then shows its refusal in the window).
- A page that does not answer is `unreachable`; the window still tries the frame.

The UI remembers each answer for a minute. While the first answer is pending the window shows
a spinner. When the page is blocked, the window says so and offers **Open in New Tab**; the next
time within the minute the menu goes straight to a new tab. An `http:` page while LarOS itself is
on `https:` would be mixed content, so it always opens in a new tab.

## Limits
- Page windows are not restored after a reload: the list of open pages lives in memory.
- Cookies of the app are first-party (same host, another port is the same site), so logins
  inside the window work like in a tab.
