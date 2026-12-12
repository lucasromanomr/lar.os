# Windows for shortcut links and installed apps

## Goal
Let people open a shortcut next to their work, with a reliable way into the browser when
a page requires its own browsing context, login, cookies or a certificate prompt.

## Behaviour
- In Add Link and Edit Link, choose a new tab (the existing default), a LarOS window or a
  separate browser window. The choice belongs to this account, shortcut and browser. The
  desktop icon, launcher, search, home screen, shortcut widget and menu share it. Modified
  clicks on anchors keep native navigation. The menu offers the other modes for one visit.
- App settings retain the existing default. The app menu also offers a separate browser window.
  An explicit LarOS window stays open even after an earlier refusal. The page bar names the
  original host and offers reload, a browser window and a tab even when a site refuses an
  iframe silently. Known refusals explain the alternatives. Never infer success from iframe load.
- Browser windows and tabs open directly on a user gesture with no opener or referrer. Popup
  policies and mobile browsers can block a window or turn it into a tab. No automatic retries.
- Save no URLs, titles or credentials in the preference. If storage is unavailable the choice
  lasts for this visit. Forget open page targets on sign-out. Removing a link forgets its mode.

## Address bar

Keep the address bar visible by default. The title bar button hides or restores the
whole row of page controls without reloading the frame. It remains reachable on the
phone and tablet. A hidden bar gives its space back to the page. Keep a way out to
the browser on a known refusal, even with the bar hidden.

Remember visibility independently per account, browser and shortcut or installed app.
Store only the internal window identifier and visibility. Apply a shortcut's choice
only on successful save. The device preference in installed app settings takes effect
immediately, including in an open window, and never restarts a container.
Browser windows and tabs keep their native controls.

## Boundaries
Resolve saved server aliases as for existing links. Only accept HTTP(S) without credentials.
Never embed the LarOS origin. A link to the exact protocol, host and port of one running local
HTTP app may use that app's existing frame listener. Preserve path, query and fragment. A
shortcut never causes a server request to an arbitrary web address. Other sites use a restricted
browser sandbox with no parent navigation or clipboard access. Respect framing and mixed-content
limits. Keep the original URL for external actions, never the listener URL.

## Checks
Exercise all modes, sign-out, edits, modifier keys, popup isolation and menu availability.
Check path-sensitive listener caching and expiry, local app matching, a cross-origin frame,
mixed content, blocked embedding and explicit fallback at 390, 820 and 1440 pixels.
