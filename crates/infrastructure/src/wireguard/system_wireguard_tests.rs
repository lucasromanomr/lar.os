//! Runs the adapter against fake `wg` and `systemctl` scripts that record their arguments.

use std::os::unix::fs::PermissionsExt;

use super::*;

const KEY: &str = "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=";

struct Fake {
    dir: tempfile::TempDir,
    wg: SystemWireguard,
}

impl Fake {
    /// `up`: whether `larwg0` exists. `sync_ok`: whether `wg syncconf` succeeds.
    fn new(up: bool, sync_ok: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let up = if up { 0 } else { 1 };
        let sync = if sync_ok { 0 } else { 1 };
        script(
            &d.join("wg"),
            &format!(
                r#"echo "wg $@" >> "{d}/args"
case "$*" in
  "--version") echo "wireguard-tools v1" ;;
  "show larwg0 dump") [ {up} = 0 ] || exit 1; printf 'priv\tpub\t51822\toff\n{KEY}\tpsk\t(none)\t10.14.0.2/32\t0\t5\t6\toff\n' ;;
  "show all listen-port") printf 'wg0\t51820\nlarwg0\t51822\n' ;;
  syncconf*) exit {sync} ;;
esac"#,
                d = d.display()
            ),
        );
        script(
            &d.join("systemctl"),
            &format!(r#"echo "systemctl $@" >> "{}/args""#, d.display()),
        );
        std::fs::write(
            d.join("route"),
            "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\n\
             eth0\t0008A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\n",
        )
        .unwrap();
        let wg =
            SystemWireguard::with_paths(d.join("etc"), d.join("wg"), d.join("systemctl"), d.join("route"));
        Self { dir, wg }
    }

    fn args(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("args")).unwrap_or_default()
    }
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn config() -> ServerConfig {
    ServerConfig {
        quick: "[Interface]\nAddress = 10.14.0.1/24\n".into(),
        sync: "[Interface]\nListenPort = 51822\n".into(),
    }
}

#[tokio::test]
async fn reads_the_link_and_the_neighbours() {
    let fake = Fake::new(true, true);
    let link = fake.wg.link().await.unwrap();
    assert!(link.running);
    assert_eq!(link.listen_port, Some(51822));
    assert_eq!(link.peers[0].rx_bytes, 5);
    let foreign = fake.wg.foreign_interfaces().await.unwrap();
    assert_eq!(foreign.len(), 1);
    assert_eq!(
        (foreign[0].name.as_str(), foreign[0].ports.as_slice()),
        ("wg0", &[51820][..])
    );
    let routes = fake.wg.routes().await.unwrap();
    assert_eq!(routes[0].net.to_string(), "192.168.8.0/24");
    assert!(!Fake::new(false, true).wg.link().await.unwrap().running);
}

#[tokio::test]
async fn live_changes_use_syncconf_with_private_files() {
    let fake = Fake::new(true, true);
    fake.wg.apply(&config(), false).await.unwrap();
    let etc = fake.dir.path().join("etc");
    let quick = etc.join("larwg0.conf");
    assert_eq!(std::fs::read_to_string(&quick).unwrap(), config().quick);
    let mode = std::fs::metadata(&quick).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let args = fake.args();
    assert!(args.contains(&format!(
        "wg syncconf larwg0 {}",
        etc.join("larwg0.sync").display()
    )));
    assert!(!args.contains("systemctl"));
}

#[tokio::test]
async fn restarts_when_asked_or_when_syncconf_fails() {
    let fake = Fake::new(true, true);
    fake.wg.apply(&config(), true).await.unwrap();
    assert!(
        fake.args()
            .contains("systemctl enable wg-quick@larwg0\nsystemctl restart wg-quick@larwg0")
    );
    let failing = Fake::new(true, false);
    failing.wg.apply(&config(), false).await.unwrap();
    assert!(failing.args().contains("systemctl restart wg-quick@larwg0"));
}

#[tokio::test]
async fn stop_disables_only_larwg0() {
    let fake = Fake::new(false, true);
    fake.wg.stop().await.unwrap();
    assert!(fake.args().contains("systemctl disable --now wg-quick@larwg0"));
}
