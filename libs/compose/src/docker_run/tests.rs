use serde_json::{Value, json};

use super::from_docker_run;
use crate::ConvertError;

/// The service mapping of a converted command.
fn service(line: &str) -> (String, Value) {
    let c = from_docker_run(line).unwrap();
    let doc: Value = serde_saphyr::from_str(&c.yaml).unwrap();
    let name = c.name.unwrap();
    let service = doc["services"][&name].clone();
    (name, service)
}

#[test]
fn a_full_command_with_quotes_and_continuations() {
    let line = r#"sudo docker run -d \
      --name=jellyfin \
      -p 8096:8096 -p 7359:7359/udp \
      -v /DATA/media:/media:ro -v config:/config \
      -e TZ="America/Sao_Paulo" -e 'GREETING=hello world' \
      --restart unless-stopped -m 1g --device /dev/dri:/dev/dri \
      --cap-add NET_ADMIN --read-only -w /app \
      jellyfin/jellyfin:10.10 --ffmpeg /usr/bin/ffmpeg"#;
    let (name, s) = service(line);
    assert_eq!(name, "jellyfin");
    assert_eq!(s["image"], "jellyfin/jellyfin:10.10");
    assert_eq!(s["container_name"], "jellyfin");
    assert_eq!(s["ports"], json!(["8096:8096", "7359:7359/udp"]));
    assert_eq!(s["volumes"], json!(["/DATA/media:/media:ro", "config:/config"]));
    assert_eq!(
        s["environment"],
        json!({"TZ": "America/Sao_Paulo", "GREETING": "hello world"})
    );
    assert_eq!(s["restart"], "unless-stopped");
    assert_eq!(s["mem_limit"], "1g");
    assert_eq!(s["devices"], json!(["/dev/dri:/dev/dri"]));
    assert_eq!(s["cap_add"], json!(["NET_ADMIN"]));
    assert_eq!(s["read_only"], true);
    assert_eq!(s["working_dir"], "/app");
    assert_eq!(s["command"], json!(["--ffmpeg", "/usr/bin/ffmpeg"]));
    let doc: Value = serde_saphyr::from_str(&from_docker_run(line).unwrap().yaml).unwrap();
    assert_eq!(doc["volumes"], json!({"config": {}}));
}

#[test]
fn grouped_and_glued_short_options() {
    let (_, s) = service("docker run -dit -p8080:80 -eA=1 -dp 9000:9000 nginx");
    assert_eq!(s["stdin_open"], true);
    assert_eq!(s["tty"], true);
    assert_eq!(s["ports"], json!(["8080:80", "9000:9000"]));
    assert_eq!(s["environment"], json!({"A": "1"}));
}

#[test]
fn name_comes_from_the_image_when_missing() {
    let (name, s) = service("docker run lscr.io/linuxserver/plex:latest");
    assert_eq!(name, "plex");
    assert!(s.get("container_name").is_none());
}

#[test]
fn host_network_privileged_and_gpus() {
    let c =
        from_docker_run("docker run --network host --privileged --gpus all --entrypoint /init img").unwrap();
    let doc: Value = serde_saphyr::from_str(&c.yaml).unwrap();
    let s = &doc["services"]["img"];
    assert_eq!(s["network_mode"], "host");
    assert_eq!(s["privileged"], true);
    assert_eq!(s["entrypoint"], "/init");
    assert_eq!(
        s["deploy"]["resources"]["reservations"]["devices"][0]["count"],
        "all"
    );
    assert!(c.warnings.iter().any(|w| w.contains("NVIDIA")));
}

#[test]
fn other_networks_and_rm_become_warnings() {
    let c = from_docker_run("docker container run --rm --net mynet --pull always alpine").unwrap();
    assert_eq!(c.warnings.len(), 3);
    assert!(!c.yaml.contains("mynet"));
}

#[test]
fn mounts_become_short_volumes() {
    let (_, s) = service(
        "docker run --mount type=bind,source=/srv,target=/srv,readonly --mount type=tmpfs,target=/tmp alpine",
    );
    assert_eq!(s["volumes"], json!(["/srv:/srv:ro"]));
    assert_eq!(s["tmpfs"], json!(["/tmp"]));
}

#[test]
fn unknown_options_are_all_listed() {
    let err = from_docker_run("docker run --env-file .env -x --sysctl=a=b nginx").unwrap_err();
    assert_eq!(
        err,
        ConvertError::UnknownFlags(vec!["--env-file".into(), "-x".into(), "--sysctl".into()])
    );
    assert_eq!(err.to_string(), "unsupported options: --env-file, -x, --sysctl");
}

#[test]
fn rejects_what_is_not_docker_run() {
    assert_eq!(from_docker_run("  "), Err(ConvertError::Empty));
    assert_eq!(from_docker_run("ls -la"), Err(ConvertError::NotDockerRun));
    assert_eq!(from_docker_run("docker ps"), Err(ConvertError::NotDockerRun));
    assert_eq!(from_docker_run("docker run -d"), Err(ConvertError::MissingImage));
    assert_eq!(
        from_docker_run("docker run -p"),
        Err(ConvertError::MissingValue("-p".into()))
    );
    assert_eq!(
        from_docker_run("docker run 'nginx"),
        Err(ConvertError::UnclosedQuote)
    );
}

#[test]
fn rejects_bad_values() {
    for line in [
        "docker run --restart sometimes nginx",
        "docker run -m lots nginx",
        "docker run -p 80:http nginx",
        "docker run --name 'a b' nginx",
        "docker run --network container:x nginx",
        "docker run --gpus many nginx",
        "docker run -v 'bad name:/x' nginx",
    ] {
        assert!(
            matches!(
                from_docker_run(line),
                Err(ConvertError::BadValue { .. } | ConvertError::Unsupported(_))
            ),
            "{line}"
        );
    }
}

#[test]
fn accepts_restart_with_retries_and_podman() {
    let (_, s) = service("podman run --restart=on-failure:3 alpine");
    assert_eq!(s["restart"], "on-failure:3");
}

#[test]
fn double_dash_ends_options() {
    let (_, s) = service("docker run -- alpine echo hi");
    assert_eq!(s["command"], json!(["echo", "hi"]));
}
