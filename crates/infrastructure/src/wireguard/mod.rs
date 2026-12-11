//! Adapters of the WireGuard VPN: the host's `wg`/`wg-quick`, the database
//! and key generation (`docs/features/wireguard.md`).

mod command;
mod dump;
mod routes;
mod sqlite_wireguard_store;
mod system_wireguard;
mod x25519_keys;

pub use sqlite_wireguard_store::SqliteWireguardStore;
pub use system_wireguard::SystemWireguard;
pub use x25519_keys::X25519Keys;
