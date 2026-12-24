# Connect Cloudflare

In Settings › Remote access, **Connect to Cloudflare** starts one guided
connection. Sign in with a Cloudflare account or paste a Cloudflare API key
once. For now, sign-in works only for members of the Cloudflare account that
owns the LarOS client. Everyone else uses a key. LarOS asks for an account or
a tunnel only when a choice is needed.
Manual connector tokens and the previous two-part setup are under **Advanced**.

An administrator can give LarOS a single Cloudflare API token at
`POST /api/v1/cloudflare/connect`. When the request omits the token, LarOS
uses the credential already saved for DNS-01 certificate challenges.

**Open Cloudflare to create a key** opens an
[account token template](https://developers.cloudflare.com/fundamentals/api/how-to/account-owned-token-template/)
named LarOS. It preselects Cloudflare Tunnel Write, DNS Write, Zone Read and
Account Settings Read. Select the account if Cloudflare asks, limit the key to
the zones the server needs, then create it, copy it and paste it into LarOS.

## Connect

- If LarOS already has a tunnel token, it keeps that tunnel after checking
  that the API credential can read it. The connector is left alone.
- Otherwise LarOS looks for active zones and offers an account choice if
  more than one account is available. It asks Cloudflare for the account
  list if the active zones do not include account details.
- LarOS checks that it can read DNS records in an active zone and list
  tunnels for the account. A successful DNS read cannot prove permission
  to edit records. LarOS makes no test write.
- LarOS reads ingress to find tunnels with a public hostname that points to
  this server's HTTP port on loopback or one of its interface addresses. If
  it finds any, it lists their names, matching hostnames, connector status
  and configuration type. A locally managed tunnel is displayed but cannot
  be chosen. A missing configuration (HTTP 404) counts as empty ingress.
  Other errors reading ingress stop discovery.
- The administrator can reuse a matching remotely managed tunnel or create
  a new one. If there are no matches, LarOS creates a remotely managed
  tunnel named after the server, adding a numeric suffix if needed. It
  removes that new tunnel if reading its token, starting the connector or
  saving the tunnel fails.
- LarOS saves a supplied API token after the checks for the current step
  succeed. This includes an account or tunnel choice response. The API
  token is available before LarOS creates a tunnel.
- Connecting makes no changes to ingress rules or DNS records. A new
  tunnel has no public address and is unreachable from the internet until
  addresses are set up. Before **Use this one**, LarOS lists the matching
  addresses that point to LarOS. All the tunnel's other addresses also pass
  through this server as soon as the connector starts. Reuse requires that explicit
  choice. **Set up app addresses** creates new public addresses only after
  the administrator confirms.

The JSON body accepts `apiToken`, `accountId`, and `choice` as optional
fields. Choice is `{"kind":"use","tunnelId":"…"}` or `{"kind":"create"}`.
The response has a `kind` of `connected`, `chooseAccount` or `chooseTunnel`,
with `tunnel`, `accounts` or `tunnels`, respectively. Neither token is
returned. Trial mode blocks this route. LarOS API token callers are subject
to the sensitive change approval rules. A held request keeps the account and
the choice visible and shows the token as `[hidden]`.

## Tunnel overview

`GET /api/v1/cloudflare/tunnel` includes `tunnelName` from the same Cloudflare
response that counts connections. LarOS saves `accountName` when Connect creates
or reuses a tunnel using an account from discovery. Polling reads the saved name
from the local database. Confirming an existing tunnel leaves its saved account
name alone. Replacing the connector token manually clears it. Both fields are
`null` when unknown. LarOS removes control characters and limits each name to
128 characters for display.

## Disconnect

`DELETE /api/v1/cloudflare/tunnel` normally disconnects locally.
With `?deleteOnCloudflare=true`, LarOS also deletes the saved tunnel if it
created it. LarOS first deletes the DNS records it created for public names
that still point to that tunnel. If a DNS record cannot be removed, the
tunnel and connector stay in place, and the error names the affected
hostname. A record that is already gone counts as removed, so deletion
can be retried.

After DNS cleanup, LarOS stops trusting the connector, stops it, clears
Cloudflare connections and deletes the tunnel before clearing the saved
token. A tunnel that is already gone counts as deleted. If deleting the
tunnel fails, LarOS keeps the token, restores the previous trust setting
and attempts to restart the connector.

The option starts off and appears only for tunnels LarOS created. Saved
publications remain listed. Disconnecting locally leaves the tunnel and its
DNS records on Cloudflare. Disconnecting with a pasted key
keeps it on the server. You can replace it in LarOS. To invalidate the old
key, delete it in the [Cloudflare account's API tokens](https://dash.cloudflare.com/?to=/:account/api-tokens).
Older keys may be in the [Cloudflare profile](https://dash.cloudflare.com/profile/api-tokens).
When using a Cloudflare account, LarOS removes the tunnel first and then forgets the sign-in. The dialog can retry forgetting the sign-in
if the tunnel was removed and the second step failed.

While [app addresses](app-addresses.md) are on, LarOS refuses to delete the
tunnel on Cloudflare (`app_addresses_tunnel_in_use`): turn them off first.

## Sign in with Cloudflare

An administrator using a browser session can start OAuth at
`POST /api/v1/cloudflare/oauth/start` and submit the authorization result to
`POST /api/v1/cloudflare/oauth/finish`. Trial mode blocks both routes. The
start request supplies the browser's origin as `returnTo`. LarOS uses PKCE
and binds each one-use attempt to that browser session for ten minutes. LarOS
API tokens cannot use the OAuth routes. The
finish response uses the same choices as Connect. If a tunnel is already saved,
LarOS checks that the new credential can read it before replacing the old one.
If tunnel setup fails after the grant is saved, retry Connect.

The hosted callback clears the authorization parameters from the address bar.
It forwards them in a fragment only to canonical private or local addresses,
and hands over an authorization code only after showing that address and
getting a click. A refused consent goes back without the extra step.
For any other address it offers a string to paste in the LarOS session that
started sign-in. The local redirect path, `/connect/cloudflare`, clears the
fragment before the app starts and submits the response once. When returning
to the tab that started sign-in, the dialog offers a field for a copied
response. If the LarOS session expired, sign in to LarOS and start a new
Cloudflare attempt. The private-address check limits where the callback can
send data, but another device on the same private network could still be the
destination, which is why the page asks. Only complete a sign-in you started,
and check that the address shown is your server.

LarOS saves the access token, rotating refresh token, their timing, and whether
the grant needs reconnection. A full backup of the database includes this
grant. A restored backup may require a new Cloudflare sign-in. A settings
export excludes the grant. A factory reset starts with an empty database and
retains the old database in its reset backup.

LarOS uses one OAuth client registered with Cloudflare for all installations.
Its identifier is public and part of the build. The client has no secret. Until
it is made public on Cloudflare, only members of the account that owns it can
sign in. Other people connect with an API key. A build without a client
identifier offers only the key.
Cloudflare's third-party OAuth behavior is not a published API contract.
Pasted API keys remain supported. Saving a key or a new grant replaces the
old credential, and LarOS attempts to revoke any previous grant. If Cloudflare
rejects the refresh grant, LarOS sends one reconnect notification. Sign in
again or save an API key to resume management. The connector keeps running.
Use `DELETE /api/v1/cloudflare/oauth` to forget and attempt to revoke the grant
without stopping the tunnel. This also works in trial mode.

`GET /api/v1/cloudflare/tunnel` reports the credential kind, reconnect status
and whether this build supports OAuth, even when a refresh fails. When the
grant needs reconnection, app-address setup reports a missing usable
credential and existing app addresses remain readable.

## Preview the connection states

Run `VITE_MOCK=1 npm --prefix web run dev` and use the origin shown by Vite
(`http://localhost:5173` by default). Sign in with a demo administrator if
prompted. Each URL opens Settings › Remote access.

| State | URL path and query | What to do |
| --- | --- | --- |
| OAuth unavailable | `/?open=settings&mockCloudflare=empty` | Open Connect to Cloudflare. |
| OAuth available | `/?open=settings&mockCloudflare=oauth` | Open Connect to Cloudflare. The demo sign-in opens example.com. Go back and paste `code=example-code&state=example-state` to continue. |
| Several accounts | `/?open=settings&mockCloudflare=accounts` | Connect with the example key below to open the account choices. |
| Existing tunnels | `/?open=settings&mockCloudflare=tunnel` | Connect with the example key below to see a tunnel with a running connector and a disabled locally managed tunnel. |
| Connected | `/?open=settings&mockCloudflare=connected` | Inspect the account, tunnel name and connector, or open Disconnect. |
| Uninstall with both kinds of public names | `/?open=installed&mockCloudflare=addresses-uninstall` | Choose Uninstall for Photo Vault in Apps. |
| Public names and removal with a credential | `/?open=settings&mockCloudflare=public-names#settings.remote.publications` | Find `archive.example.com` with an app that no longer exists, then open its removal confirmation. |
| Removal without a credential | `/?open=settings&mockCloudflare=public-names-no-credential#settings.remote.publications` | Open the removal confirmation for `archive.example.com`. |
| Needs reconnection | `/?open=settings&mockCloudflare=reconnect` | Choose Sign in again, or use a key. |
| Missing permission | `/?open=settings&mockCloudflare=permission` | Connect with the example key below to see the permission error. |
| No active domain | `/?open=settings&mockCloudflare=no-domain` | Connect with the example key below to see the active-domain error. |

Use `example-key` in any mock key field. To see Cloudflare cancellation in the
OAuth mock, paste `error=access_denied&state=example-state` after returning to
LarOS.
