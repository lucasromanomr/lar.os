# Opening an app's page in a window

## Goal
An installed app's web page can open inside a LarOS window instead of a browser tab, so it
sits next to the other windows, snaps, minimises to the Dock and shows in Mission Control.

## Behaviour
- The context menu of an installed app (desktop icon, iPhone/iPad home tile, Apps list; right
  click or long press) has **Open in Window** right under **Open**. It is disabled when the app
  has no web page. **Open in Browser Window** requests a separate browser window on a user
  gesture, preserving the original app address and leaving the app preference unchanged.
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

## Frame listener
Most pages a window can't show are refused for two reasons the app owner rarely changes: the
app forbids framing, or LarOS is on `https:` and the app on `http:` (mixed content). So LarOS
serves the app's page itself, on a port of its own, and the window loads it from there:

`POST /api/v1/apps/{id}/frame` `{ "secure": true }` → `{ "port": 41234 }` (or `null`)

- The server opens one listener per app web port and scheme (`secure` = LarOS's page is on
  HTTPS; the listener then uses LarOS's certificates, so the frame is HTTPS too) on the same
  address as LarOS's HTTP listener, and keeps it until LarOS stops. `port` is `null` when the
  app has no web page or its page is HTTPS already (the app's own address is used then).
- The listener forwards to the app **at the server address the browser reached**, never to
  loopback: an app published only on `127.0.0.1`, or reached through a public or tailnet
  address, stays out of reach (502). Nothing that wasn't already on the home network is exposed.
- Requests: LarOS's cookies (`lar_session`, `lar_gate`) are removed before they reach the app,
  like on gateway routes.
- Answers: `X-Frame-Options` and every `frame-ancestors` directive are removed, and one
  `frame-ancestors` naming only LarOS's own origins (`http://<host>[:port]`, and
  `https://<host>[:port]` when LarOS has HTTPS) is added; the rest of the app's policy stays.
  `Set-Cookie` for a `lar_*` name is dropped, since cookies are shared by every port of a host.
  A redirect to the app's own port becomes a path, so the browser stays on the listener.
- `GET /.lar/frame-check` on the listener answers 204 when the app accepts a connection (502
  otherwise), readable by any page (CORS). The UI asks it first, with a 4 s timeout: a firewall
  in front of the random port, or an HTTPS certificate the browser doesn't trust there, makes
  the window fall back to the app's own address and the framing check below.
- The listener is used only when the app's address has the same host name as LarOS's page.

## Framing check
Used when there is no frame listener for the app (see above).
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

The UI remembers each answer for a minute for that app and page. While the first answer is
pending the window shows a spinner. On a known refusal or mixed content, the window explains
the restriction. A [browser window or tab](shortcut-windows.md) remains available without
losing the LarOS window, including when an embedded sign-in does not work.

## Limits
- Page windows are not restored after a reload: the list of open pages lives in memory.
- Frame listeners take a random port at each start and stay open until LarOS stops.
- Cookies of the app are first-party (same host, another port is the same site), so logins
  inside the window work like in a tab.

## Public app addresses

Through the Cloudflare tunnel, page windows use the public HTTPS address. LarOS serves automatic app addresses with a framing policy that allows the chosen LarOS name. From any other LarOS publication, the app opens in a tab. Explicit publications keep the app's own framing headers. If its page cannot be framed, LarOS offers to open it in a tab. The tunnel uses no local frame listener or mixed-content URL. See [App addresses](app-addresses.md).
