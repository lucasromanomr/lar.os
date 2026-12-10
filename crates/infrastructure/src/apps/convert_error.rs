//! `lar-compose` conversion errors as domain rules, each with its own code so
//! the UI can word it in the user's language.

use lar_compose::{ConvertError, ValueKind};
use lar_domain::DomainError;

/// The rule a failed conversion broke; the English text stays for logs.
pub(super) fn convert_error(e: ConvertError) -> DomainError {
    let message = e.to_string();
    match e {
        ConvertError::Empty => DomainError::invalid("custom_command_empty", message),
        ConvertError::NotDockerRun => DomainError::invalid("custom_not_docker_run", message),
        ConvertError::UnclosedQuote => DomainError::invalid("custom_quote_unclosed", message),
        ConvertError::MissingImage => DomainError::invalid("custom_image_missing", message),
        ConvertError::MissingValue(flag) => {
            DomainError::invalid("custom_value_missing", message).with("flag", flag)
        }
        ConvertError::UnknownFlags(flags) => {
            DomainError::invalid("custom_flags_unsupported", message).with("flags", flags.join(", "))
        }
        ConvertError::Unsupported(option) => {
            DomainError::invalid("custom_option_unsupported", message).with("option", option)
        }
        ConvertError::BadValue { what, value } => {
            DomainError::invalid(bad_value_code(what), message).with("value", value)
        }
        ConvertError::PortRange => DomainError::invalid("custom_port_range", message),
        ConvertError::MemoryTooLow => DomainError::invalid("custom_memory_too_low", message),
        ConvertError::Write(reason) => DomainError::External {
            what: "compose writer",
            reason,
        },
    }
}

fn bad_value_code(what: ValueKind) -> &'static str {
    match what {
        ValueKind::Image => "custom_bad_image",
        ValueKind::Name => "custom_bad_name",
        ValueKind::Port => "custom_bad_port",
        ValueKind::EnvVar => "custom_bad_env",
        ValueKind::RestartPolicy => "custom_bad_restart",
        ValueKind::VolumeName => "custom_bad_volume_name",
        ValueKind::Size => "custom_bad_size",
        ValueKind::HostPath => "custom_bad_host_path",
        ValueKind::ContainerPath => "custom_bad_container_path",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_value_and_the_english_text() {
        let e = convert_error(ConvertError::BadValue {
            what: ValueKind::Port,
            value: "80:http".into(),
        });
        assert_eq!(e.code(), Some("custom_bad_port"));
        assert_eq!(e.to_string(), "80:http is not a valid port");
        assert!(matches!(e, DomainError::Rule { params, .. } if params == [("value", "80:http".to_owned())]));
        let write = convert_error(ConvertError::Write("boom".into()));
        assert!(matches!(write, DomainError::External { .. }));
    }
}
