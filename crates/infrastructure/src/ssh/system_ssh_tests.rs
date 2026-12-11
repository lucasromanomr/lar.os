//! Runs the adapter against fake `systemctl` and `sshd` scripts that record their arguments.

use std::os::unix::fs::PermissionsExt;

use super::*;

struct Fake {
    dir: tempfile::TempDir,
    ssh: SystemSsh,
}

impl Fake {
    /// `includes`: whether the fake `sshd` applies the rule file (its main
    /// configuration includes `sshd_config.d`). `active`: the service state.
    fn new(includes: bool, active: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir(d.join("conf.d")).unwrap();
        let rule = d.join("conf.d/10-lar-tailnet.conf");
        let state = if active { "active" } else { "inactive" };
        let boot = if active { "enabled" } else { "disabled" };
        script(
            &d.join("systemctl"),
            &format!(
                r#"echo "$@" >> "{d}/args"
case "$*" in
  "show --property=LoadState --value ssh.service") echo loaded ;;
  "show --property=LoadState --value ssh.socket") echo not-found ;;
  "is-active ssh") echo {state}; [ {state} = active ] ;;
  "is-enabled ssh") echo {boot} ;;
esac"#,
                d = d.display()
            ),
        );
        script(
            &d.join("sshd"),
            &format!(
                r#"[ "$1" = "-t" ] && exit 0
echo "port 22"
case "$3" in *addr=192.0.2.1) [ {includes} = true ] && [ -f "{rule}" ] && echo "denyusers *" ;; esac
exit 0"#,
                rule = rule.display()
            ),
        );
        let ssh = SystemSsh::with_paths(vec![d.join("missing"), d.join("sshd")], d.join("systemctl"), rule);
        Self { dir, ssh }
    }

    fn args(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("args")).unwrap_or_default()
    }

    fn rule_exists(&self) -> bool {
        self.dir.path().join("conf.d/10-lar-tailnet.conf").exists()
    }
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn reads_the_service_and_the_rule_file() {
    let fake = Fake::new(true, true);
    let s = fake.ssh.status().await.unwrap();
    assert!(s.installed && s.running && s.enabled_at_boot && !s.tailnet_only);
    let off = Fake::new(true, false).ssh.status().await.unwrap();
    assert!(off.installed && !off.running && !off.enabled_at_boot);
}

#[tokio::test]
async fn without_sshd_is_not_installed() {
    let dir = tempfile::tempdir().unwrap();
    let ssh = SystemSsh::with_paths(
        vec![dir.path().join("sshd")],
        "false".into(),
        dir.path().join("rule"),
    );
    assert_eq!(ssh.status().await.unwrap(), SshStatus::default());
    assert!(matches!(
        ssh.set_tailnet_only(true).await,
        Err(DomainError::Unavailable("sshd"))
    ));
}

#[tokio::test]
async fn starts_and_stops_with_the_boot_switch() {
    let fake = Fake::new(true, false);
    fake.ssh.set_running(true).await.unwrap();
    fake.ssh.set_running(false).await.unwrap();
    let args = fake.args();
    assert!(args.contains("enable --now ssh\n"), "{args}");
    assert!(args.contains("disable --now ssh\n"), "{args}");
    assert!(
        !args.contains("disable --now ssh.socket"),
        "no socket to stop: {args}"
    );
}

#[tokio::test]
async fn writes_checks_and_removes_the_rule_reloading_a_running_server() {
    let fake = Fake::new(true, true);
    fake.ssh.set_tailnet_only(true).await.unwrap();
    assert!(fake.rule_exists());
    assert!(fake.ssh.status().await.unwrap().tailnet_only);
    let written = std::fs::read_to_string(fake.dir.path().join("conf.d/10-lar-tailnet.conf")).unwrap();
    assert_eq!(written, RULE);
    fake.ssh.set_tailnet_only(false).await.unwrap();
    assert!(!fake.rule_exists());
    assert_eq!(fake.args().matches("reload ssh").count(), 2);
}

#[tokio::test]
async fn a_rule_sshd_ignores_is_removed_and_reported() {
    let fake = Fake::new(false, true);
    let e = fake.ssh.set_tailnet_only(true).await.unwrap_err();
    assert_eq!(e.code(), Some("ssh_config_not_included"));
    assert!(!fake.rule_exists());
    assert!(!fake.args().contains("reload"));
}

#[tokio::test]
async fn a_stopped_server_is_not_reloaded() {
    let fake = Fake::new(true, false);
    fake.ssh.set_tailnet_only(true).await.unwrap();
    assert!(!fake.args().contains("reload"));
}
