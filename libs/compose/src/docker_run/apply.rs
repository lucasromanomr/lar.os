//! What each `docker run` option does to the service.

use serde_json::{Value, json};

use crate::flags::Flag;
use crate::service::{Service, is_name, is_size};
use crate::{ConvertError, ValueKind};

/// The service read so far, and what the user should know about it.
#[derive(Debug, Default)]
pub(super) struct Parsed {
    pub service: Service,
    pub warnings: Vec<String>,
}

impl Parsed {
    /// An option without a value, turned on or off.
    pub(super) fn switch(&mut self, flag: Flag, on: bool) -> Result<(), ConvertError> {
        let s = &mut self.service;
        match flag {
            Flag::Privileged => s.privileged = on,
            Flag::ReadOnly => s.read_only = on,
            Flag::Init => s.init = on,
            Flag::Interactive => s.stdin_open = on,
            Flag::Tty => s.tty = on,
            Flag::Detach => {}
            Flag::Remove => self
                .warnings
                .push("--rm is ignored: apps are kept until removed".into()),
            _ => return Err(ConvertError::MissingValue(format!("{flag:?}"))),
        }
        Ok(())
    }

    /// An option with its value.
    pub(super) fn apply(&mut self, flag: Flag, value: &str) -> Result<(), ConvertError> {
        let s = &mut self.service;
        match flag {
            Flag::Publish => s.ports.push(port(value)?),
            Flag::Volume => self.volume(value)?,
            Flag::Mount => self.mount(value)?,
            Flag::Env => self.env(value)?,
            Flag::Name if is_name(value) => s.container_name = Some(value.to_owned()),
            Flag::Name => return bad(ValueKind::Name, value),
            Flag::Restart => s.restart = Some(restart(value)?),
            Flag::Network => self.network(value)?,
            Flag::Device => s.devices.push(value.to_owned()),
            Flag::CapAdd => s.cap_add.push(value.to_owned()),
            Flag::CapDrop => s.cap_drop.push(value.to_owned()),
            Flag::Memory => s.mem_limit = Some(size(value, "--memory")?),
            Flag::ShmSize => s.shm_size = Some(size(value, "--shm-size")?),
            Flag::Gpus => self.gpus(value)?,
            Flag::Workdir => s.working_dir = Some(value.to_owned()),
            Flag::Entrypoint => s.entrypoint = Some(value.to_owned()),
            Flag::Hostname => s.hostname = Some(value.to_owned()),
            Flag::User => s.user = Some(value.to_owned()),
            Flag::Label => {
                let (k, v) = value.split_once('=').unwrap_or((value, ""));
                s.labels.insert(k.to_owned(), Value::String(v.to_owned()));
            }
            Flag::AddHost => s.extra_hosts.push(value.to_owned()),
            Flag::Dns => s.dns.push(value.to_owned()),
            Flag::Tmpfs => s.tmpfs.push(value.to_owned()),
            Flag::SecurityOpt => s.security_opt.push(value.to_owned()),
            Flag::GroupAdd => s.group_add.push(value.to_owned()),
            Flag::Platform => s.platform = Some(value.to_owned()),
            Flag::Pull => self
                .warnings
                .push("--pull is ignored: Lar pulls images itself".into()),
            _ => self.switch(flag, value != "false")?,
        }
        Ok(())
    }

    fn volume(&mut self, value: &str) -> Result<(), ConvertError> {
        let source = value.split(':').next().unwrap_or_default();
        if value.contains(':') && !source.starts_with(['/', '.', '~', '$']) {
            if !is_name(source) {
                return bad(ValueKind::VolumeName, source);
            }
            if !self.service.named_volumes.iter().any(|v| v == source) {
                self.service.named_volumes.push(source.to_owned());
            }
        }
        if source.starts_with('.') {
            self.warnings
                .push(format!("{source} is relative to the app folder"));
        }
        self.service.volumes.push(value.to_owned());
        Ok(())
    }

    /// `--mount type=bind,source=/a,target=/b,readonly` as a short volume.
    fn mount(&mut self, value: &str) -> Result<(), ConvertError> {
        let (mut kind, mut source, mut target, mut ro) = ("volume", "", "", false);
        for part in value.split(',') {
            match part.split_once('=') {
                Some(("type", v)) => kind = v,
                Some(("source" | "src", v)) => source = v,
                Some(("target" | "destination" | "dst", v)) => target = v,
                Some(("readonly" | "ro", v)) => ro = v != "false",
                None if part == "readonly" || part == "ro" => ro = true,
                _ => return unsupported(format!("--mount {part}")),
            }
        }
        if target.is_empty() {
            return Err(ConvertError::MissingValue("--mount target".into()));
        }
        if kind == "tmpfs" {
            self.service.tmpfs.push(target.to_owned());
            return Ok(());
        }
        if kind != "bind" && kind != "volume" {
            return unsupported(format!("--mount type={kind}"));
        }
        let suffix = if ro { ":ro" } else { "" };
        let short = if source.is_empty() {
            format!("{target}{suffix}")
        } else {
            format!("{source}:{target}{suffix}")
        };
        self.volume(&short)
    }

    fn env(&mut self, value: &str) -> Result<(), ConvertError> {
        let (key, val) = match value.split_once('=') {
            Some((k, v)) => (k, v),
            None => {
                self.warnings
                    .push(format!("{value} had no value; set it before installing"));
                (value, "")
            }
        };
        if key.is_empty() || key.contains(char::is_whitespace) {
            return bad(ValueKind::EnvVar, value);
        }
        self.service
            .environment
            .insert(key.to_owned(), Value::String(val.to_owned()));
        Ok(())
    }

    fn network(&mut self, value: &str) -> Result<(), ConvertError> {
        match value {
            "host" | "none" => self.service.network_mode = Some(value.to_owned()),
            "bridge" | "default" => {}
            other if other.starts_with("container:") => {
                return unsupported("--network container:...".into());
            }
            other => self.warnings.push(format!(
                "network {other} is not used; pick a network in the app settings"
            )),
        }
        Ok(())
    }

    fn gpus(&mut self, value: &str) -> Result<(), ConvertError> {
        let value = value.trim_matches('"');
        let device = if value == "all" {
            json!({ "driver": "nvidia", "count": "all", "capabilities": ["gpu"] })
        } else if let Ok(n) = value.parse::<u32>() {
            json!({ "driver": "nvidia", "count": n, "capabilities": ["gpu"] })
        } else if let Some(ids) = value.strip_prefix("device=") {
            let ids: Vec<&str> = ids.split(',').collect();
            json!({ "driver": "nvidia", "device_ids": ids, "capabilities": ["gpu"] })
        } else {
            return unsupported(format!("--gpus {value}"));
        };
        self.service.gpus = Some(device);
        self.warnings
            .push("--gpus needs an NVIDIA GPU and its container runtime".into());
        Ok(())
    }
}

fn unsupported<T>(option: String) -> Result<T, ConvertError> {
    Err(ConvertError::Unsupported(option))
}

fn bad<T>(what: ValueKind, value: &str) -> Result<T, ConvertError> {
    Err(ConvertError::BadValue {
        what,
        value: value.to_owned(),
    })
}

/// A `-p` value: `80`, `8080:80`, `127.0.0.1:8080:80/udp`, `[::1]:80:80`.
fn port(value: &str) -> Result<String, ConvertError> {
    let (body, proto) = value.split_once('/').unwrap_or((value, "tcp"));
    let ok_proto = matches!(proto, "tcp" | "udp" | "sctp");
    let ok_body = body
        .chars()
        .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.' | '-' | '[' | ']'))
        && body
            .rsplit(':')
            .next()
            .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '-'));
    if ok_proto && ok_body {
        Ok(value.to_owned())
    } else {
        bad(ValueKind::Port, value)
    }
}

fn restart(value: &str) -> Result<String, ConvertError> {
    let (policy, count) = value.split_once(':').unwrap_or((value, ""));
    let ok = match policy {
        "no" | "always" | "unless-stopped" => count.is_empty(),
        "on-failure" => count.is_empty() || count.parse::<u32>().is_ok(),
        _ => false,
    };
    if ok {
        Ok(value.to_owned())
    } else {
        bad(ValueKind::RestartPolicy, value)
    }
}

fn size(value: &str, flag: &str) -> Result<String, ConvertError> {
    if is_size(value) {
        Ok(value.to_ascii_lowercase())
    } else {
        bad(ValueKind::Size, &format!("{flag} {value}"))
    }
}
