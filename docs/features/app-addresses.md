# App addresses

App addresses give installed HTTP apps their own public HTTPS names through a Cloudflare tunnel. For example, with LarOS at `home.example.com`, an app called Notes can open at `notes-home.example.com`. LarOS determines the names from the app IDs and handles new installs automatically. Explicit publications of enabled routes take precedence.

## Set up

1. In **Settings → Remote access**, save the Cloudflare tunnel token and the Cloudflare API token. Either order works. Saving the second credential offers **Set up addresses**.
2. Select a zone and review the suggested LarOS name. LarOS prefers its existing publication, then a rule created in the Cloudflare dashboard, then a new name such as `laros.example.com`. You can edit the name and preview a few addresses before accepting.
3. Confirm that apps will be reachable from the internet behind LarOS sign-in. Adopting a dashboard rule changes its origin to LarOS over loopback, keeping its other settings. The connector must be running on the LarOS machine and be the only connected connector.

**Not now** leaves the feature off. You can return through **App addresses**, under **Public names**. Turning off automatic addresses keeps the LarOS name published, including a name created or adopted during setup. Turn off app addresses before unpublishing the chosen name.

Cloudflare Access rules on the LarOS name do not cover the automatic app addresses. LarOS sign-in protects those addresses. To apply Cloudflare Access as well, configure it for `*.<zone>` in Cloudflare.

## Per-app names

The app address list includes every installed app. An HTTP app gets its automatic address on installation. Administrators can enter a custom label, restore the automatic name, or turn the address off and on. An enabled explicit publication takes precedence. A tunnel rule made in the Cloudflare dashboard can be reported as hand-made when it points directly to the app. Editing a LarOS address leaves those rules intact.

A custom label is a single DNS label with ASCII letters, digits and inner hyphens. It is stored in lowercase, takes at most 63 characters and must fit in a 253-character hostname with its zone. Two hyphens in positions three and four are reserved. The first label of the LarOS name, `larosapp` and `www` are reserved. The label `laros` is also reserved when LarOS is at the zone apex. For example, `TV` becomes `tv.example.com` in `example.com`.

Custom labels are unique and cannot be saved over another app's automatic name, even when either app is off. If a later install would normally claim an existing custom label, that app uses a hashed automatic name. If the hashed name also collides, the list reports a conflict and the colliding automatic address is unavailable. Disabling the wildcard keeps the per-app choices. A scope change can make a saved label invalid. The address list reports the ignored label and resolution uses the automatic name. Uninstalling discards the choice so a reinstall starts with the automatic name.

Saving or previewing a custom label checks for specific DNS records and specific tunnel rules. A wildcard can coexist with a custom label. Cloudflare checks need a usable credential. Restoring the automatic name and changing the per-app enabled setting use local configuration. The address list can report that hand-made rules are unknown when Cloudflare is unavailable.

## API

These routes require an administrator's browser session and are unavailable in trial mode. The path prefix is `/api/v1/cloudflare/app-addresses`.

| Method and path | Result |
|---|---|
| `GET /` | Setup status and one row per installed app, including its name, icon, address state, effective name, stored custom label, automatic name and any reason or ignored label. `handMadeKnown` reports whether Cloudflare rules could be checked. |
| `PUT /{appId}/label` | Save a checked custom address from `{ label }`. |
| `DELETE /{appId}/label` | Restore the automatic name. |
| `PUT /{appId}/enabled` | Turn the app's wildcard address on or off using `{ enabled }`. |
| `POST /{appId}/label/preview` | Check `{ label }` and return its normalized hostname without saving. |

A single SQLite read transaction supplies the installed apps, per-app names, wildcard settings, gateway routes and publications for the local directory. Saving a custom address checks Cloudflare before taking SQLite's write lock and revalidates the local inputs before committing. The unique index is the last guard when two apps choose the same name.

## Access and limits

- One zone, one chosen LarOS name and one connector. Use the zone apex or a name one level below it. Apps that serve their page over HTTPS on their own port have no automatic address yet.
- Members can reach and see only apps they have access to. Signing out revokes derived app sessions. Changing or turning off an address revokes its derived sessions in the same transaction, including any sessions left on the new name. Uninstalling removes the app’s name and derived sessions together. The migration ends existing derived sessions because they lack an app binding. Tickets use the original name and directory revision. The change applies to new requests and upgrades from the commit on. Streams and WebSockets already open stay connected until they disconnect.
- Automatic and custom addresses block writes and WebSocket upgrades from sibling app names or the chosen LarOS name, and from same-site requests with a missing or opaque origin. Independent origins such as `auth.example.com` can still post to an app. An unused, disabled or previously assigned name in the selected zone gives the same 404, including through plain HTTP, the gate and app entry.
- Automatic and custom addresses can open in a LarOS page window. An explicit publication keeps the app's own framing policy and may require a separate tab.
- Cloudflare Free allows up to 100 MB per upload. Phone apps usually cannot pass the LarOS sign-in page. Use Tailscale for them. For Home Assistant, configure `use_x_forwarded_for` and `trusted_proxies` for LarOS.

See [Cloudflare Tunnel](cloudflare-tunnel.md) and [Gateway](gateway.md).
