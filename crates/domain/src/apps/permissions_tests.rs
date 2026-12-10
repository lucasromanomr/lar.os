//! Tests of what an app's compose file asks for.

use super::*;

#[test]
fn plain_apps_ask_for_nothing() {
    let f = ComposeFile::parse(
        "services:\n  a:\n    image: x\n    volumes: ['/srv/AppData/a:/c', '/etc/localtime:/etc/localtime:ro', 'named:/n']\n",
    )
    .unwrap();
    let p = Permissions::of(&f, "/srv/AppData/a", "/srv");
    assert_eq!(p, Permissions::default());
    assert!(!p.is_elevated());
}

#[test]
fn lists_every_power() {
    let f = ComposeFile::parse(
        "services:
  a:
    image: x
    network_mode: host
    privileged: true
    pid: host
    devices: ['/dev/dri:/dev/dri', '/dev/dri']
    cap_add: [NET_ADMIN]
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
      - /srv/Media:/media
      - {type: bind, source: /etc, target: /host-etc}
      - /srvx:/x
",
    )
    .unwrap();
    let p = Permissions::of(&f, "/srv/AppData/a", "/srv/");
    assert!(p.host_network && p.privileged && p.host_processes && p.docker_socket);
    assert_eq!(p.devices, ["/dev/dri"]);
    assert_eq!(p.capabilities, ["NET_ADMIN"]);
    assert_eq!(p.shared_folders, ["/srv/Media"]);
    assert_eq!(p.system_paths, ["/etc", "/srvx"]);
    assert!(p.is_elevated());
    assert!(Permissions::default().within(&p));
    assert!(p.within(&p));
    assert!(!p.within(&Permissions::default()));
    let more = Permissions {
        capabilities: vec!["SYS_ADMIN".into()],
        ..p.clone()
    };
    assert!(!more.within(&p));
}

#[test]
fn other_namespaces_and_unconfined_options_are_elevated() {
    let f = ComposeFile::parse(
        "services:
  a:
    image: x
    userns_mode: host
    security_opt: ['no-new-privileges:true', 'seccomp=unconfined', 'apparmor:unconfined', 'label:disable']
    device_cgroup_rules: ['c 189:* rmw']
    devices: [{source: /dev/ttyUSB0, target: /dev/ttyUSB0}]
",
    )
    .unwrap();
    let p = Permissions::of(&f, "/srv/AppData/a", "/srv");
    assert!(p.host_processes);
    assert_eq!(
        p.security_options,
        ["apparmor:unconfined", "label:disable", "seccomp=unconfined"]
    );
    assert_eq!(p.devices, ["/dev/ttyUSB0", "c 189:* rmw"]);
    assert!(p.is_elevated());
    let fewer = Permissions {
        security_options: vec![],
        ..p.clone()
    };
    assert!(fewer.within(&p) && !p.within(&fewer));
}

#[test]
fn sensitive_folders_count_as_system_paths() {
    let f = ComposeFile::parse(
        "services:
  a:
    image: x
    volumes:
      - /srv/AppData:/all-apps
      - /srv/AppData/other/db:/db
      - /srv:/everything
      - /srv/Media/../../etc:/sneaky
      - /run/docker.sock:/d.sock
      - /srv/AppData/a/config:/config
      - /srv/Photos:/photos
",
    )
    .unwrap();
    let p = Permissions::of(&f, "/srv/AppData/a", "/srv");
    assert_eq!(
        p.system_paths,
        [
            "/srv",
            "/srv/AppData",
            "/srv/AppData/other/db",
            "/srv/Media/../../etc"
        ]
    );
    assert_eq!(p.shared_folders, ["/srv/Photos"]);
    assert!(p.docker_socket);
}
