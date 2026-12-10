# 0004. HTTPS and the reverse proxy inside the server binary

**Status:** accepted, 2026-12-10.

**Context.** LarOS needs HTTPS with the owner's domain, a certificate for the home network, one address per app, and access from outside (Tailscale and Cloudflare Tunnel). The usual approach in similar systems is to install nginx or Caddy in front and generate config files for it. That adds one more process to update, more memory on the Pi, a text-generated configuration format (a classic source of injection) and failures that only show up at 3 a.m., when an nginx reload rejects a file.

**Decision.** `lar-server` itself listens on ports 80 and 443, terminates TLS with `rustls` (crypto provider `ring`, so `cargo zigbuild` needs no extra C toolchain and no license outside the allowed list) and forwards requests to apps with `hyper`. Certificates come from three sources: a local authority created by LarOS (`rcgen`), Let's Encrypt over ACME (`instant-acme`, HTTP-01 and DNS-01 challenges) and Tailscale (`tailscale cert`). Certificates are swapped in memory, without restarting anything. Tailscale and `cloudflared` stay external programs, run as processes or containers.

**Consequences.**
- One binary fewer to maintain and no text-generated configuration.
- Each app's route, the sign-in gate and the security headers live in Rust and are tested like the rest.
- LarOS needs ports 80 and 443 free. Anyone already running nginx or Caddy leaves `LAR_HTTPS_ADDR` empty, moves `LAR_ADDR` to an internal address (for example `127.0.0.1:3000`) and points their proxy at it, keeping port 80 for the proxy.
- The whole process goes down if the gateway does, so it must never panic on network input, and header sizes are bounded.
