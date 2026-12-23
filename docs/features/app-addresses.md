# App addresses

App addresses give installed HTTP apps their own public HTTPS names through a Cloudflare tunnel. For example, with LarOS at `home.example.com`, an app called Notes can open at `notes-home.example.com`. LarOS determines the names from the app IDs and handles new installs automatically. Explicit publications of enabled routes take precedence.

## Set up

1. In **Settings → Remote access**, save the Cloudflare tunnel token and the Cloudflare API token. Either order works. Saving the second credential offers **Set up addresses**.
2. Select a zone and review the suggested LarOS name. LarOS prefers its existing publication, then a rule created in the Cloudflare dashboard, then a new name such as `laros.example.com`. You can edit the name and preview a few addresses before accepting.
3. Confirm that apps will be reachable from the internet behind LarOS sign-in. Adopting a dashboard rule changes its origin to LarOS over loopback, keeping its other settings. The connector must be running on the LarOS machine and be the only connected connector.

**Not now** leaves the feature off. You can return through **App addresses**, under **Public names**. Turning off automatic addresses keeps the LarOS name published, including a name created or adopted during setup. Turn off app addresses before unpublishing the chosen name.

Cloudflare Access rules on the LarOS name do not cover the automatic app addresses. LarOS sign-in protects those addresses. To apply Cloudflare Access as well, configure it for `*.<zone>` in Cloudflare.

## Access and limits

- One zone, one chosen LarOS name and one connector. Use the zone apex or a name one level below it. Apps that serve their page over HTTPS on their own port have no automatic address yet.
- Members can reach only apps they have access to. Signing out revokes the derived app sessions. WebSockets already open survive until they disconnect.
- Automatic addresses block writes and WebSocket upgrades from sibling app names or the chosen LarOS name, and from same-site requests with a missing or opaque origin.
- Automatic addresses can open in a LarOS page window. An explicit publication keeps the app's own framing policy and may require a separate tab.
- Cloudflare Free allows up to 100 MB per upload. Phone apps usually cannot pass the LarOS sign-in page. Use Tailscale for them. For Home Assistant, configure `use_x_forwarded_for` and `trusted_proxies` for LarOS.

See [Cloudflare Tunnel](cloudflare-tunnel.md) and [Gateway](gateway.md).
