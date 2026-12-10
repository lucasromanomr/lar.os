# lar-compose

Builds a one-service Docker Compose file from what people already have at hand:

- a `docker run …` command copied from a README (`from_docker_run`);
- a short form with an image, ports, folders, variables, restart policy and memory limit (`from_form`).

Both return a [`Conversion`]: the Compose YAML, a suggested app name and warnings for
anything that was dropped or that the user should check. Unknown `docker run` flags are
an error that lists every one of them, so nothing is silently lost.

The crate knows nothing about Lar: it has its own types and error, and the Lar adapter
(`lar-infrastructure`) converts them to domain types.

```rust
let c = lar_compose::from_docker_run(
    "docker run -d --name web -p 8080:80 -v /srv/web:/usr/share/nginx/html:ro nginx:alpine",
)?;
assert_eq!(c.name.as_deref(), Some("web"));
println!("{}", c.yaml);
# Ok::<(), lar_compose::ConvertError>(())
```

## Supported `docker run` options
`-p/--publish`, `-v/--volume`, `--mount type=bind|volume`, `-e/--env`, `--name`, `--restart`,
`--network/--net`, `--device`, `--cap-add`, `--cap-drop`, `--privileged`, `-m/--memory`,
`--gpus`, `--read-only`, `-w/--workdir`, `--entrypoint`, `-h/--hostname`, `-u/--user`,
`-l/--label`, `--shm-size`, `--add-host`, `--dns`, `--tmpfs`, `--init`, `--security-opt`,
`--group-add`, `--platform`, `-i`, `-t`, and `-d`. `--rm` and `--pull`
have no meaning for an installed app and only produce a warning. Words after the image are the command.
