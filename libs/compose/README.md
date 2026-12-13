# lar-compose

Convert a `docker run` command or form fields into a one-service Docker
Compose file. LarOS uses this library to help users add custom apps.
[App installation guide](../../docs/features/apps.md) · [Project website](https://lucasromanomr.github.io/lar.os/)

- `from_docker_run` parses the command as text and reports all unsupported flags.
- `from_form` accepts an image, ports, folders, environment variables, restart
  policy, and a memory limit.
- Both return a `Conversion` with Compose YAML, an optional app name, and
  warnings about options that need review. The caller decides what to do
  with the resulting YAML. The library runs no commands and has no I/O.

```rust
let conversion = lar_compose::from_docker_run(
    "docker run -d --name web -p 8080:80 -v /srv/web:/usr/share/nginx/html:ro nginx:alpine",
)?;
assert_eq!(conversion.name.as_deref(), Some("web"));
println!("{}", conversion.yaml);
# Ok::<(), lar_compose::ConvertError>(())
```

## Supported Docker flags

`-p/--publish`, `-v/--volume`, `--mount type=bind|volume`, `-e/--env`, `--name`, `--restart`,
`--network/--net`, `--device`, `--cap-add`, `--cap-drop`, `--privileged`, `-m/--memory`,
`--gpus`, `--read-only`, `-w/--workdir`, `--entrypoint`, `-h/--hostname`, `-u/--user`,
`-l/--label`, `--shm-size`, `--add-host`, `--dns`, `--tmpfs`, `--init`, `--security-opt`,
`--group-add`, `--platform`, `-i`, `-t`, and `-d`. The conversion warns when
`--rm` or `--pull` appears because those flags do not carry over to an installed
app. Arguments after the image become the service command.

Run `cargo test -p lar-compose` from the repository root. Public types and
functions are in [`src/lib.rs`](src/lib.rs).
