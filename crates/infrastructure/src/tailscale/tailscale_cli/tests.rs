//! Runs the adapter against a fake `tailscale` script that records its arguments.

use std::os::unix::fs::PermissionsExt;

use lar_domain::tailscale::{AuthKey, DeviceName};

use super::*;

struct Fake {
    dir: tempfile::TempDir,
    cli: TailscaleCli,
}

impl Fake {
    /// A fake client answering `status --json` with `status` and exit code `code`.
    fn new(status: &str, code: i32) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("status.json"), status).unwrap();
        std::fs::write(d.join("tun"), "").unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        let mut params = rcgen::CertificateParams::new(vec!["lar.tail1.ts.net".into()]).unwrap();
        params.not_after = rcgen::date_time_ymd(2030, 3, 1);
        std::fs::write(d.join("cert.pem"), params.self_signed(&key).unwrap().pem()).unwrap();
        let script = format!(
            r#"#!/bin/sh
D="{d}"
echo "$@" >> "$D/args"
case "$1" in
  status) cat "$D/status.json"; exit {code} ;;
  serve|funnel)
    if [ "$2" = "status" ]; then cat "$D/serve.json" 2>/dev/null || echo '{{}}'; exit 0; fi
    if [ "$3" = "off" ]; then rm -f "$D/serve.json"; exit 0; fi
    printf '{{"Web":{{"lar.tail1.ts.net:%s":{{"Handlers":{{"/":{{"Proxy":"%s"}}}}}}}}}}' "${{3#--https=}}" "$4" > "$D/serve.json" ;;
  cert) cp "$D/cert.pem" "$3"; echo "KEY" > "$5" ;;
  up) for a in "$@"; do case "$a" in --auth-key=file:*) cat "${{a#--auth-key=file:}}" > "$D/key-seen";; esac; done ;;
esac
"#,
            d = d.display()
        );
        let program = d.join("tailscale");
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cli = TailscaleCli::with_paths(
            program,
            "true".into(),
            d.join("tun"),
            "http://127.0.0.1:9/never".into(),
            d.join("work"),
        )
        .unwrap();
        Self { dir, cli }
    }

    fn args(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("args")).unwrap_or_default()
    }
}

const RUNNING: &str = r#"{"BackendState":"Running","Self":{"HostName":"lar","DNSName":"lar.tail1.ts.net.",
    "TailscaleIPs":["100.64.0.1"]},"CertDomains":["lar.tail1.ts.net"]}"#;

#[tokio::test]
async fn reads_each_state() {
    let fake = Fake::new(RUNNING, 0);
    assert_eq!(fake.cli.status().await.unwrap().state, TailscaleState::Running);

    let down = Fake::new("", 1);
    assert_eq!(
        down.cli.status().await.unwrap().state,
        TailscaleState::ServiceDown
    );

    std::fs::remove_file(fake.dir.path().join("tun")).unwrap();
    assert_eq!(fake.cli.status().await.unwrap().state, TailscaleState::MissingTun);

    let missing = TailscaleCli::with_paths(
        "lar-no-such-tailscale".into(),
        "true".into(),
        "/dev/null".into(),
        String::new(),
        fake.dir.path().join("w2"),
    )
    .unwrap();
    assert_eq!(
        missing.status().await.unwrap().state,
        TailscaleState::NotInstalled
    );
}

#[tokio::test]
async fn up_hands_the_key_through_a_deleted_file() {
    let fake = Fake::new(RUNNING, 0);
    let options = UpOptions {
        auth_key: Some(AuthKey::parse("tskey-auth-k123-SECRETabc").unwrap()),
        hostname: Some(DeviceName::parse("lar").unwrap()),
        ssh: true,
        ..UpOptions::default()
    };
    fake.cli.up(&options).await.unwrap();
    let args = fake.args();
    assert!(
        args.starts_with("up --reset --accept-dns=false --hostname=lar --ssh --auth-key=file:"),
        "{args}"
    );
    assert!(
        !args.contains("SECRET"),
        "the key never reaches the arguments: {args}"
    );
    let seen = std::fs::read_to_string(fake.dir.path().join("key-seen")).unwrap();
    assert_eq!(seen, "tskey-auth-k123-SECRETabc");
    let left = std::fs::read_dir(fake.dir.path().join("work")).unwrap().count();
    assert_eq!(left, 0, "the key file is gone");
}

#[tokio::test]
async fn up_without_key_returns_once_running() {
    let fake = Fake::new(RUNNING, 0);
    fake.cli.up(&UpOptions::default()).await.unwrap();
    assert!(fake.args().contains("up --reset --accept-dns=false"));
}

#[tokio::test]
async fn gets_the_ts_net_certificate() {
    let fake = Fake::new(RUNNING, 0);
    let issued = fake.cli.certificate("lar.tail1.ts.net").await.unwrap();
    assert!(issued.material.chain_pem.contains("BEGIN CERTIFICATE"));
    assert_eq!(issued.material.key_pem.trim(), "KEY");
    let secs = issued
        .not_after
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert_eq!(secs, 1_898_553_600);
    assert_eq!(
        std::fs::read_dir(fake.dir.path().join("work")).unwrap().count(),
        0
    );

    for bad in [
        "example.com",
        "lar.tail1.ts.net --cert-file=/etc/passwd",
        "-x.ts.net",
    ] {
        assert!(fake.cli.certificate(bad).await.is_err(), "{bad}");
    }
}

#[test]
fn up_arguments() {
    let options = UpOptions {
        exit_node: true,
        advertise_lan: true,
        ..UpOptions::default()
    };
    let lan = vec!["192.168.8.0/24".to_owned()];
    assert_eq!(
        up_args(&options, &lan),
        [
            "up",
            "--reset",
            "--accept-dns=false",
            "--advertise-exit-node",
            "--advertise-routes=192.168.8.0/24"
        ]
    );
    assert!(
        !up_args(&options, &[])
            .iter()
            .any(|a| a.starts_with("--advertise-routes"))
    );
}

#[tokio::test]
async fn serves_and_unserves_a_port() {
    let fake = Fake::new(RUNNING, 0);
    assert!(fake.cli.served().await.unwrap().is_empty());
    let entry = ServedPort {
        port: 8443,
        target_port: 41_001,
        funnel: false,
    };
    fake.cli.serve(&entry).await.unwrap();
    assert_eq!(fake.cli.served().await.unwrap(), [entry]);
    fake.cli.unserve(8443).await.unwrap();
    assert!(fake.cli.served().await.unwrap().is_empty());
    let args = fake.args();
    assert!(
        args.contains("serve --bg --https=8443 http://127.0.0.1:41001"),
        "{args}"
    );
    assert!(
        args.contains("funnel --https=8443 off") && args.contains("serve --https=8443 off"),
        "{args}"
    );

    let funnel = ServedPort {
        funnel: true,
        ..entry
    };
    fake.cli.serve(&funnel).await.unwrap();
    assert!(
        fake.args()
            .contains("funnel --bg --https=8443 http://127.0.0.1:41001")
    );
}
