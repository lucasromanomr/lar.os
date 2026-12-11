//! SQLite adapter for the server (`wireguard_server`) and its devices (`wireguard_clients`).

use std::net::Ipv4Addr;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::wireguard::{
    ClientName, DnsServers, Endpoint, Ipv4Net, KeyPair, PublicKey, SecretKey, ServerSettings, StoredServer,
    WgClient, WgClientId, WireguardStore,
};
use sqlx::SqlitePool;
use time::OffsetDateTime;

/// The WireGuard tables.
#[derive(Debug, Clone)]
pub struct SqliteWireguardStore {
    pool: SqlitePool,
}

impl SqliteWireguardStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn corrupt(table: &'static str) -> impl Fn(DomainError) -> DomainError {
    move |e| DomainError::external(table, format!("corrupt row: {e}"))
}

#[derive(sqlx::FromRow)]
struct ServerRow {
    private_key: String,
    public_key: String,
    endpoint: String,
    port: i64,
    subnet: String,
    route_all: bool,
    dns: String,
    enabled: bool,
}

impl ServerRow {
    fn into_server(self) -> Result<StoredServer, DomainError> {
        let subnet = Ipv4Net::parse(&self.subnet).ok_or_else(|| DomainError::Invalid(self.subnet.clone()))?;
        let port = u16::try_from(self.port).map_err(|_| DomainError::Invalid("port".into()))?;
        Ok(StoredServer {
            settings: ServerSettings::new(
                Endpoint::parse(&self.endpoint)?,
                port,
                subnet,
                self.route_all,
                DnsServers::parse(&self.dns)?,
            )?,
            keys: KeyPair {
                private: SecretKey::parse(&self.private_key)?,
                public: PublicKey::parse(&self.public_key)?,
            },
            enabled: self.enabled,
        })
    }
}

#[derive(sqlx::FromRow)]
struct ClientRow {
    id: i64,
    name: String,
    address: String,
    private_key: String,
    public_key: String,
    preshared_key: String,
    enabled: bool,
    created_at: i64,
}

impl ClientRow {
    fn into_client(self) -> Result<WgClient, DomainError> {
        Ok(WgClient {
            id: WgClientId(self.id),
            name: ClientName::new(&self.name)?,
            address: self
                .address
                .parse::<Ipv4Addr>()
                .map_err(|e| DomainError::Invalid(e.to_string()))?,
            keys: KeyPair {
                private: SecretKey::parse(&self.private_key)?,
                public: PublicKey::parse(&self.public_key)?,
            },
            preshared: SecretKey::parse(&self.preshared_key)?,
            enabled: self.enabled,
            created_at: OffsetDateTime::from_unix_timestamp(self.created_at)
                .map_err(|e| DomainError::Invalid(e.to_string()))?,
        })
    }
}

#[async_trait]
impl WireguardStore for SqliteWireguardStore {
    async fn server(&self) -> Result<Option<StoredServer>, DomainError> {
        sqlx::query_as::<_, ServerRow>(
            "SELECT private_key, public_key, endpoint, port, subnet, route_all, dns, enabled
             FROM wireguard_server WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map(|row| row.into_server().map_err(corrupt("wireguard_server")))
        .transpose()
    }

    async fn save_server(&self, server: &StoredServer) -> Result<(), DomainError> {
        let s = &server.settings;
        sqlx::query(
            "INSERT INTO wireguard_server
               (id, private_key, public_key, endpoint, port, subnet, route_all, dns, enabled)
             VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET
               private_key = excluded.private_key, public_key = excluded.public_key,
               endpoint = excluded.endpoint, port = excluded.port, subnet = excluded.subnet,
               route_all = excluded.route_all, dns = excluded.dns, enabled = excluded.enabled",
        )
        .bind(server.keys.private.expose_base64())
        .bind(server.keys.public.to_base64())
        .bind(s.endpoint.to_string())
        .bind(i64::from(s.port))
        .bind(s.subnet.to_string())
        .bind(s.route_all)
        .bind(s.dns.joined())
        .bind(server.enabled)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn clients(&self) -> Result<Vec<WgClient>, DomainError> {
        sqlx::query_as::<_, ClientRow>(
            "SELECT id, name, address, private_key, public_key, preshared_key, enabled, created_at
             FROM wireguard_clients ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db)?
        .into_iter()
        .map(|row| row.into_client().map_err(corrupt("wireguard_clients")))
        .collect()
    }

    async fn insert_client(
        &self,
        name: &ClientName,
        address: Ipv4Addr,
        keys: &KeyPair,
        preshared: &SecretKey,
    ) -> Result<WgClient, DomainError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let row = sqlx::query_as::<_, ClientRow>(
            "INSERT INTO wireguard_clients
               (name, address, private_key, public_key, preshared_key, enabled, created_at)
             VALUES (?, ?, ?, ?, ?, 1, ?)
             RETURNING id, name, address, private_key, public_key, preshared_key, enabled, created_at",
        )
        .bind(name.as_str())
        .bind(address.to_string())
        .bind(keys.private.expose_base64())
        .bind(keys.public.to_base64())
        .bind(preshared.expose_base64())
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(d) if d.is_unique_violation() => DomainError::conflict(
                "wireguard_client_name_taken",
                format!("a device named {} already exists", name.as_str()),
            )
            .with("name", name.as_str()),
            other => db(other),
        })?;
        row.into_client()
    }

    async fn set_client_enabled(&self, id: WgClientId, enabled: bool) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE wireguard_clients SET enabled = ? WHERE id = ?")
            .bind(enabled)
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("device {}", id.0)));
        }
        Ok(())
    }

    async fn delete_client(&self, id: WgClientId) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM wireguard_clients WHERE id = ?")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("device {}", id.0)));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn pair(n: u8) -> KeyPair {
        KeyPair {
            private: SecretKey::from_bytes([n; 32]),
            public: PublicKey::from_bytes([n + 1; 32]),
        }
    }

    #[tokio::test]
    async fn keeps_the_server_and_its_devices() {
        let store = SqliteWireguardStore::new(db::memory().await.unwrap());
        assert!(store.server().await.unwrap().is_none());
        let server = StoredServer {
            settings: ServerSettings::new(
                Endpoint::parse("casa.example.com").unwrap(),
                51822,
                Ipv4Net::parse("10.14.0.0/24").unwrap(),
                true,
                DnsServers::parse("1.1.1.1, 9.9.9.9").unwrap(),
            )
            .unwrap(),
            keys: pair(1),
            enabled: true,
        };
        store.save_server(&server).await.unwrap();
        let mut off = server.clone();
        off.enabled = false;
        store.save_server(&off).await.unwrap();
        assert_eq!(store.server().await.unwrap().unwrap(), off);

        let name = ClientName::new("phone").unwrap();
        let ip = Ipv4Addr::new(10, 14, 0, 2);
        let phone = store
            .insert_client(&name, ip, &pair(5), &SecretKey::from_bytes([9; 32]))
            .await
            .unwrap();
        assert!(phone.enabled);
        let e = store
            .insert_client(
                &name,
                Ipv4Addr::new(10, 14, 0, 3),
                &pair(6),
                &SecretKey::from_bytes([9; 32]),
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), Some("wireguard_client_name_taken"));
        store.set_client_enabled(phone.id, false).await.unwrap();
        assert!(!store.clients().await.unwrap()[0].enabled);
        store.delete_client(phone.id).await.unwrap();
        assert!(store.clients().await.unwrap().is_empty());
        assert!(matches!(
            store.delete_client(phone.id).await,
            Err(DomainError::NotFound(_))
        ));
    }
}
