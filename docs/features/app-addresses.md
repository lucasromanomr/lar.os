# App addresses

App addresses give installed HTTP apps their own public HTTPS names through a Cloudflare tunnel. For example, with LarOS at `home.example.com`, an app called Notes can open at `notes-home.example.com`. LarOS suggests names based on the app IDs. Explicit publications of enabled routes take precedence.

## Set up

1. In **Settings → Remote access**, connect to Cloudflare. LarOS offers **Set up addresses** once the connection is ready.
2. Select a domain and review the suggested LarOS name. LarOS prefers its existing publication, then a rule created in the Cloudflare dashboard, then a new name such as `laros.example.com`. You can edit the name and preview a few addresses before accepting.
3. Choose **Create addresses automatically**. It is on by default and gives eligible installed and future apps an address, honoring saved per-app choices. With it off, LarOS prepares the wildcard but leaves every app’s LarOS address off until you turn it on in the list. Enabled addresses are reachable from the internet behind LarOS sign-in. Adopting a dashboard rule changes its origin to LarOS over loopback, keeping its other settings. The connector must be running on the LarOS machine and be the only connected connector.

**Not now** leaves the feature off. You can return through **App addresses**, immediately after the Cloudflare group and before **Public names**. Turning off **Use app addresses** keeps the LarOS name published, including a name created or adopted during setup. Turn off app addresses before unpublishing the chosen name.

The setup and enable dialogs keep the internet exposure confirmation and any change to an existing name visible. **Learn more** opens guidance on Cloudflare Access, upload limits, phone apps and Home Assistant. Cloudflare Access rules on the LarOS name do not cover automatic app addresses. LarOS sign-in protects those addresses. To apply Cloudflare Access as well, configure it for `*.<zone>` in Cloudflare.

## Per-app names

The app address list includes every installed app. An eligible HTTP app gets an address on installation when the setting for new apps is on. Administrators can enter a custom label, restore the automatic name, or turn the address off and on. An enabled explicit publication takes precedence. Names made on Cloudflare are listed separately, in tunnel rule order, when they point directly to an app. LarOS keeps the first match when the same name appears more than once and skips names it already manages as publications or routes. A port shared by several apps does not identify a single app. An HTTPS-only app can still show its Cloudflare names. Editing or turning off a LarOS address leaves those Cloudflare names working.

A custom label is a single DNS label with ASCII letters, digits and inner hyphens. It is stored in lowercase, takes at most 63 characters and must fit in a 253-character hostname with its zone. Two hyphens in positions three and four are reserved. The first label of the LarOS name, `larosapp` and `www` are reserved. The label `laros` is also reserved when LarOS is at the zone apex. For example, `TV` becomes `tv.example.com` in `example.com`.

Custom labels are unique and cannot be saved over another app's automatic name, even when either app is off. If a later install would normally claim an existing custom label, that app uses a hashed automatic name. If the hashed name also collides, the list reports a conflict and the colliding automatic address is unavailable. Turning app addresses off keeps per-app labels and on/off choices. When you enable the feature again with automatic creation on, saved choices still apply. Enabling with automatic creation off turns every installed app’s LarOS address off and keeps its saved label. A scope change can make a saved label invalid. The address list reports the ignored label and resolution uses the automatic name. Uninstalling discards the app’s label and on/off choice. Reinstalling follows the current setting for new apps and uses the suggested name if enabled.

Saving or previewing a custom label checks for specific DNS records and specific tunnel rules. A wildcard can coexist with a custom label. Cloudflare checks need a usable credential. Restoring the automatic name and changing the per-app enabled setting use local configuration. The address list can report that hand-made rules are unknown when Cloudflare is unavailable.

## In Settings

Open **Settings → Remote access → App addresses** to see the address and state of every installed app. **Create addresses automatically** here applies only to new installs. Changing it leaves installed apps as they are. The same row is available in the app’s details. Use the row’s actions to open or copy an address or turn it on or off. Choose **Edit** when the row has room, or **Edit address** in its actions menu when space is tight. A published app links to **Public names**. Names made on Cloudflare appear below the LarOS address in both places. Open or copy each name from its own line. Change those names on Cloudflare. When Cloudflare cannot be reached, the list reports that those addresses could not be checked.

The edit dialog shows the fixed end of the address beside the name and updates the preview as you type. **Back to automatic**, next to the field, restores the app’s automatic address. The footer contains **Cancel** and **Save**. **Save** checks the name and applies it. Update links and apps that used the old address after changing it or turning it off. A successful install shows its address and an **Open** link when app addresses are on and the app has an address.

The editor uses the domain from the saved configuration, including when no automatic address is available. Member details can show the LarOS address for an app the member can access, including from the local network. The local Open action still uses the local app page. The uninstall dialog also lists hand-made names when available. Uninstalling leaves those names on Cloudflare. If a LarOS publication remains after uninstalling, its hostname returns 404 until an enabled gateway route serves it again.

### Browser mock

With the web mock enabled, open `/?open=settings&mockCloudflare=addresses-all` to jump to the list. The mock keeps changes for the visit.

| `mockCloudflare` value | What to look for |
|---|---|
| `addresses-all` | Movie Night uses `tv.example.com` and lists `movies.example.com` and `watch.example.com` from Cloudflare. DNS Shield is off in LarOS and lists `dns.example.com`. Home Brain is HTTPS-only and lists `smart-home.example.com`. Home Radio uses `radio-laros.example.com` and lists `radio.example.com`. Photo Vault uses `photos.example.com`. Reader uses `reader-laros.example.com` with an ignored name. Backup Worker has no page and Document Archive has a conflict. |
| `addresses-off` | The group switch is off. Turn it on to open the short dialog and try either option. Movie Night's Cloudflare names, `dns.example.com`, `smart-home.example.com` and `radio.example.com` are still listed. Photo Vault keeps `photos.example.com`. |
| `addresses-guided` | Turn on **Use app addresses** to open guided setup. The option starts on. Turn it off to see example names and the manual setup message. |
| `addresses-all-off` | App addresses are set up with automatic creation off. Each eligible app has a **Turn on** action. Change the Settings switch to see that the listed apps stay off. |
| `addresses-custom` | Movie Night at `tv.example.com`, with **Back to automatic** in the editor. |
| `addresses-save-conflict` | Edit Movie Night and save `tv` to see the name-in-use error. |
| `addresses-save-unreachable` | Save a new name to see the Cloudflare check error. |
| `addresses-ignored` | Reader uses `reader-laros.example.com` because the saved name cannot be used. |
| `addresses-unknown` | The Cloudflare names could not be checked. LarOS addresses such as `radio-laros.example.com` remain visible. |
| `addresses-install` | Notes Hub completes after five seconds and opens at `notes-hub-laros.example.com`. |

## API

These routes require an administrator's browser session and are unavailable in trial mode. The path prefix is `/api/v1/cloudflare/app-addresses`.

| Method and path | Result |
|---|---|
| `GET /` | Setup status, the configured `zone` and one row per installed app. The response includes `autoNewApps`. Each row includes its LarOS address state and an ordered `handMadeHostnames` list. `handMadeKnown` distinguishes an unavailable check from a successful check that found no names. |
| `PUT /` | Enable app addresses. Omitting `autoNewApps` defaults to true. |
| `PUT /new-apps` | Set the preference for future installs with `{ enabled }`. App addresses must already be enabled. |
| `PUT /{appId}/label` | Save a checked custom address from `{ label }`. |
| `DELETE /{appId}/label` | Restore the automatic name. |
| `PUT /{appId}/enabled` | Turn the app's wildcard address on or off using `{ enabled }`. |
| `POST /{appId}/label/preview` | Check `{ label }` and return its normalized hostname without saving. |

Authenticated app details can request `GET /api/v1/apps?id=<appId>&address=true`. For an app the user can see, `displayAddress` reports the LarOS address without changing how the normal overview opens apps.

A single SQLite read transaction supplies the installed apps, per-app names, wildcard settings, gateway routes and publications for the local directory. Saving a custom address checks Cloudflare before taking SQLite's write lock and revalidates the local inputs before committing. The unique index is the last guard when two apps choose the same name.

## Access and limits

- One zone, one chosen LarOS name and one connector. Use the zone apex or a name one level below it. Apps that serve their page over HTTPS on their own port have no automatic address yet.
- Members can reach and see only apps they have access to. Signing out revokes derived app sessions. Changing or turning off an address revokes its derived sessions in the same transaction, including any sessions left on the new name. Uninstalling removes the app’s name and derived sessions together. The migration ends existing derived sessions because they lack an app binding. Tickets use the original name and directory revision. The change applies to new requests and upgrades from the commit on. Streams and WebSockets already open stay connected until they disconnect.
- The password is typed only on the LarOS name. An app address without a session sends the browser to the LarOS sign-in page (`/open-app`) and comes back through a single-use ticket. The app shares its address with whatever LarOS would show there, so nothing under `/.lar/` on an app address asks for a password.
- Automatic and custom addresses take writes and WebSocket upgrades only from their own address. Requests from any other name of the domain are refused, and so are same-site requests with a missing or opaque origin. An app that must receive writes from another name of the domain (a sign-in server that posts its answer, for example) needs its own published route instead of the automatic address.
- An unused, disabled or previously assigned name in the selected zone gives the same 404, including through plain HTTP, the gate and app entry.
- Automatic and custom addresses can open in a LarOS page window. An explicit publication keeps the app's own framing policy and may require a separate tab.
- Cloudflare Free allows up to 100 MB per upload. Phone apps usually cannot pass the LarOS sign-in page. Use Tailscale for them. For Home Assistant, configure `use_x_forwarded_for` and `trusted_proxies` for LarOS.

See [Cloudflare Tunnel](cloudflare-tunnel.md) and [Gateway](gateway.md).
