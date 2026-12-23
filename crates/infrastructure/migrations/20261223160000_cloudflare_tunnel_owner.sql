-- Tracks the tunnel that LarOS created so only that tunnel can be deleted remotely.
ALTER TABLE cloudflare_tunnel ADD COLUMN created_tunnel_id TEXT;
