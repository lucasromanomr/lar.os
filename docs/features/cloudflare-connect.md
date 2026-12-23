# Connect Cloudflare

An administrator can give LarOS a single Cloudflare API token at
`POST /api/v1/cloudflare/connect`. When the request omits the token, LarOS
uses the credential already saved for DNS-01 certificate challenges.

[Create an API token](https://dash.cloudflare.com/profile/api-tokens?permissionGroupKeys=%5B%7B%22key%22%3A%22dns%22%2C%22type%22%3A%22edit%22%7D%2C%7B%22key%22%3A%22zone%22%2C%22type%22%3A%22read%22%7D%2C%7B%22key%22%3A%22account_settings%22%2C%22type%22%3A%22read%22%7D%5D&accountId=%2A&zoneId=all&name=LarOS).
The link preselects DNS Edit, Zone Read and Account Settings Read. Add
**Cloudflare Tunnel: Edit** to the account by hand. Cloudflare's
[token template documentation](https://developers.cloudflare.com/fundamentals/api/how-to/account-owned-token-template/)
does not list a template key for that permission. Limit the token to the
accounts and zones the server needs.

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
  tunnel has no public hostname. Reusing a tunnel keeps its existing
  routing and access settings, so its existing public names may begin
  serving traffic when the connector starts.

The JSON body accepts `apiToken`, `accountId`, and `choice` as optional
fields. Choice is `{"kind":"use","tunnelId":"…"}` or `{"kind":"create"}`.
The response has a `kind` of `connected`, `chooseAccount` or `chooseTunnel`,
with `tunnel`, `accounts` or `tunnels`, respectively. Neither token is
returned. Trial mode blocks this route. LarOS API token callers are subject
to the sensitive change approval rules. A held request keeps the account and
the choice visible and shows the token as `[hidden]`.

## Disconnect

`DELETE /api/v1/cloudflare/tunnel` normally disconnects locally.
With `?deleteOnCloudflare=true`, LarOS also deletes the saved tunnel if it
created it. LarOS stops trusting the connector, stops it, clears Cloudflare
connections and deletes the tunnel before clearing the saved token. A
tunnel that is already gone counts as deleted. If Cloudflare fails, LarOS
keeps the token, restores the previous trust setting and attempts to restart the
connector.
The option does not remove DNS records or saved publications.
While [app addresses](app-addresses.md) are on, LarOS refuses to delete the
tunnel on Cloudflare (`app_addresses_tunnel_in_use`): turn them off first.
