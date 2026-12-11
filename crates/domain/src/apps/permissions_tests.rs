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

fn of(yaml: &str) -> Permissions {
    Permissions::of(&ComposeFile::parse(yaml).unwrap(), "/srv/AppData/a", "/srv")
}

#[test]
fn paths_compose_fills_in_later_are_system_paths() {
    let p = of("services:
  a:
    image: x
    volumes:
      - ${HOME}:/host
      - ${UNSET:-/}:/root-fs
      - $HOME/x:/y
      - ~/.ssh:/ssh
      - /srv/AppData/a/${SUB}:/sub
      - {type: bind, source: $PWD, target: /pwd}
      - /srv/AppData/a/$$literal:/fine
");
    assert_eq!(
        p.system_paths,
        [
            "$HOME/x",
            "$PWD",
            "${HOME}",
            "${UNSET:-/}",
            "/srv/AppData/a/${SUB}",
            "~/.ssh"
        ]
    );
    assert!(p.is_elevated());
}

#[test]
fn volumes_backed_by_a_driver_are_system_paths() {
    let p = of("services:
  a:
    image: x
    volumes: ['root:/host', 'remote:/r', 'theirs:/t', 'plain:/p', 'local:/l']
volumes:
  root: {driver_opts: {type: none, o: bind, device: /}}
  remote: {driver: some/nfs-plugin}
  theirs: {external: true}
  plain: {}
  local: {driver: local}
");
    assert_eq!(p.system_paths, ["/", "volume:remote", "volume:theirs"]);
}

#[test]
fn other_containers_are_system_paths() {
    let p = of("services:
  a:
    image: x
    volumes_from: [db]
    network_mode: container:vpn
    pid: container:other
  b:
    image: x
    network_mode: service:a
");
    assert_eq!(
        p.system_paths,
        [
            "network_mode:container:vpn",
            "pid:container:other",
            "volumes_from:db"
        ]
    );
    assert!(!p.host_processes && !p.host_network);
}

#[test]
fn files_read_from_outside_the_app_folder_are_system_paths() {
    let p = of("services:
  a:
    image: x
    env_file: [/etc/lar/lar.env, {path: ../other/.env}, ./app.env, '$HOME/.env']
  b:
    image: x
    env_file: ~/.env
configs:
  c: {file: /etc/shadow}
  ok: {file: ./c.conf}
secrets:
  s: {file: '${SECRET_FILE}'}
  fine: {file: s.txt}
");
    assert_eq!(
        p.system_paths,
        [
            "$HOME/.env",
            "${SECRET_FILE}",
            "../other/.env",
            "/etc/lar/lar.env",
            "/etc/shadow",
            "~/.env"
        ]
    );
}

#[test]
fn builds_runtimes_and_kernel_settings_are_elevated() {
    let p = of("services:
  a:
    build: /
    runtime: nvidia
    sysctls: {net.ipv4.ip_forward: 1}
    cgroup_parent: /system.slice
  b:
    build: {dockerfile: Dockerfile}
");
    assert_eq!(p.system_paths, ["build:.", "build:/", "runtime:nvidia"]);
    assert_eq!(p.security_options, ["cgroup_parent:/system.slice", "sysctls"]);
    assert!(p.is_elevated());
}

#[test]
fn ordinary_volumes_and_files_ask_for_nothing_new() {
    let p = of("services:
  a:
    image: x
    env_file: ./app.env
    volumes:
      - data:/data
      - {type: volume, source: cache, target: /cache}
      - /srv/AppData/a/config:/config
    network_mode: service:b
  b:
    image: x
    env_file: [app.env, {path: ./more.env, required: false}]
volumes:
  data:
  cache: {driver: local}
configs:
  c: {file: ./c.conf}
secrets:
  s: {file: ./s.txt}
");
    assert_eq!(p, Permissions::default());
}
