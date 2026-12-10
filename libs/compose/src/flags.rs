//! The `docker run` options this crate understands.

/// One `docker run` option, whatever spelling was used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flag {
    Publish,
    Volume,
    Mount,
    Env,
    Name,
    Restart,
    Network,
    Device,
    CapAdd,
    CapDrop,
    Privileged,
    Memory,
    Gpus,
    ReadOnly,
    Workdir,
    Entrypoint,
    Hostname,
    User,
    Label,
    ShmSize,
    AddHost,
    Dns,
    Tmpfs,
    Init,
    SecurityOpt,
    GroupAdd,
    Platform,
    Interactive,
    Tty,
    Detach,
    Remove,
    Pull,
}

/// Long names, without the leading `--`.
const LONG: &[(&str, Flag)] = &[
    ("publish", Flag::Publish),
    ("volume", Flag::Volume),
    ("mount", Flag::Mount),
    ("env", Flag::Env),
    ("name", Flag::Name),
    ("restart", Flag::Restart),
    ("network", Flag::Network),
    ("net", Flag::Network),
    ("device", Flag::Device),
    ("cap-add", Flag::CapAdd),
    ("cap-drop", Flag::CapDrop),
    ("privileged", Flag::Privileged),
    ("memory", Flag::Memory),
    ("gpus", Flag::Gpus),
    ("read-only", Flag::ReadOnly),
    ("workdir", Flag::Workdir),
    ("entrypoint", Flag::Entrypoint),
    ("hostname", Flag::Hostname),
    ("user", Flag::User),
    ("label", Flag::Label),
    ("shm-size", Flag::ShmSize),
    ("add-host", Flag::AddHost),
    ("dns", Flag::Dns),
    ("tmpfs", Flag::Tmpfs),
    ("init", Flag::Init),
    ("security-opt", Flag::SecurityOpt),
    ("group-add", Flag::GroupAdd),
    ("platform", Flag::Platform),
    ("interactive", Flag::Interactive),
    ("tty", Flag::Tty),
    ("detach", Flag::Detach),
    ("rm", Flag::Remove),
    ("pull", Flag::Pull),
];

/// One-letter names.
const SHORT: &[(char, Flag)] = &[
    ('p', Flag::Publish),
    ('v', Flag::Volume),
    ('e', Flag::Env),
    ('m', Flag::Memory),
    ('w', Flag::Workdir),
    ('h', Flag::Hostname),
    ('u', Flag::User),
    ('l', Flag::Label),
    ('i', Flag::Interactive),
    ('t', Flag::Tty),
    ('d', Flag::Detach),
];

impl Flag {
    /// The option called `--name`.
    pub(crate) fn long(name: &str) -> Option<Self> {
        LONG.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
    }

    /// The option called `-c`.
    pub(crate) fn short(c: char) -> Option<Self> {
        SHORT.iter().find(|(s, _)| *s == c).map(|(_, f)| *f)
    }

    /// Whether the option is followed by a value.
    pub(crate) fn takes_value(self) -> bool {
        !matches!(
            self,
            Self::Privileged
                | Self::ReadOnly
                | Self::Init
                | Self::Interactive
                | Self::Tty
                | Self::Detach
                | Self::Remove
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_both_spellings() {
        assert_eq!(Flag::long("net"), Some(Flag::Network));
        assert_eq!(Flag::short('p'), Some(Flag::Publish));
        assert_eq!(Flag::long("env-file"), None);
        assert_eq!(Flag::short('x'), None);
    }

    #[test]
    fn switches_take_no_value() {
        assert!(!Flag::Privileged.takes_value());
        assert!(Flag::Memory.takes_value());
    }
}
