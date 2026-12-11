use super::super::CreateClient;
use super::super::fakes::World;
use super::*;
use lar_domain::wireguard::WireguardStore;

fn input(port: u16, subnet: &str) -> ServerInput {
    ServerInput {
        enabled: true,
        endpoint: "casa.example.com".into(),
        port,
        subnet: subnet.into(),
        route_all: false,
        dns: "1.1.1.1".into(),
    }
}

#[tokio::test]
async fn first_setup_makes_keys_and_starts() {
    let world = World::empty();
    ConfigureServer::new(world.wg())
        .execute(input(51822, "10.14.0.0/24"))
        .await
        .unwrap();
    let saved = world.store.server().await.unwrap().unwrap();
    assert!(saved.enabled);
    assert_eq!(world.host.log(), vec!["apply restart"]);
    assert!(world.host.last_quick().contains("ListenPort = 51822"));
}

#[tokio::test]
async fn refuses_ports_and_networks_in_use() {
    let world = World::empty();
    let configure = ConfigureServer::new(world.wg());
    let e = configure.execute(input(51820, "10.14.0.0/24")).await.unwrap_err();
    assert_eq!(e.code(), Some("wireguard_port_in_use"));
    let e = configure
        .execute(input(51822, "192.168.8.0/24"))
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some("wireguard_subnet_overlap"));
    let e = configure.execute(input(51822, "nope")).await.unwrap_err();
    assert_eq!(e.code(), Some("wireguard_bad_subnet"));
    assert!(world.host.log().is_empty());
}

#[tokio::test]
async fn keeps_keys_and_reloads_live_when_only_dns_changes() {
    let world = World::running().await;
    let keys = world.store.server().await.unwrap().unwrap().keys;
    let mut change = input(51822, "10.14.0.0/24");
    change.dns = "9.9.9.9".into();
    ConfigureServer::new(world.wg()).execute(change).await.unwrap();
    assert_eq!(world.store.server().await.unwrap().unwrap().keys, keys);
    assert_eq!(world.host.log().last().unwrap(), "apply live");
}

#[tokio::test]
async fn off_stops_and_network_changes_wait_for_no_devices() {
    let world = World::running().await;
    CreateClient::new(world.wg()).execute("phone").await.unwrap();
    let e = ConfigureServer::new(world.wg())
        .execute(input(51822, "10.20.0.0/24"))
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some("wireguard_subnet_has_devices"));
    let mut off = input(51822, "10.14.0.0/24");
    off.enabled = false;
    ConfigureServer::new(world.wg()).execute(off).await.unwrap();
    assert_eq!(world.host.log().last().unwrap(), "stop");
}

#[tokio::test]
async fn needs_the_tools_to_start() {
    let world = World::empty();
    world.host.no_tools();
    let e = ConfigureServer::new(world.wg())
        .execute(input(51822, "10.14.0.0/24"))
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some("wireguard_not_installed"));
}
