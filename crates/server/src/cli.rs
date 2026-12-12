//! Interprets command-line arguments before server startup.

use std::ffi::OsString;
use std::path::Path;

pub(super) const USAGE: &str = "\
Usage: lar [--version | --help]
       lar migrate legacy [--apply --backup <dir>]
       lar recover settings <prepared-file>

Run without arguments to start the server.
  -V, --version  Print the version
  -h, --help     Show this help";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Command<'a> {
    Serve,
    Version,
    Help,
    Migrate { backup: Option<&'a Path> },
    RecoverSettings { prepared: &'a Path },
}

pub(super) fn parse(args: &[OsString]) -> Result<Command<'_>, &'static str> {
    match args {
        [] => Ok(Command::Serve),
        [flag] if flag == "--version" || flag == "-V" => Ok(Command::Version),
        [flag] if flag == "--help" || flag == "-h" => Ok(Command::Help),
        [command, subject, path] if command == "recover" && subject == "settings" => {
            Ok(Command::RecoverSettings {
                prepared: Path::new(path),
            })
        }
        [command, ..] if command == "recover" => Err("expected 'lar recover settings <prepared-file>'"),
        [command, source] if command == "migrate" && (source == "legacy" || source == "homeio") => {
            Ok(Command::Migrate { backup: None })
        }
        [command, source, apply, flag, dir]
            if command == "migrate"
                && (source == "legacy" || source == "homeio")
                && apply == "--apply"
                && flag == "--backup" =>
        {
            Ok(Command::Migrate {
                backup: Some(Path::new(dir)),
            })
        }
        [command, ..] if command == "migrate" => {
            Err("expected 'lar migrate legacy [--apply --backup <dir>]'")
        }
        _ => Err("unexpected command-line argument"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_server_and_information_flags() {
        assert_eq!(parse(&[]), Ok(Command::Serve));
        for (flag, command) in [
            ("--version", Command::Version),
            ("-V", Command::Version),
            ("--help", Command::Help),
            ("-h", Command::Help),
        ] {
            assert_eq!(parse(&[flag.into()]), Ok(command));
        }
    }

    #[test]
    fn preserves_the_migration_commands() {
        assert_eq!(
            parse(&["migrate".into(), "legacy".into()]),
            Ok(Command::Migrate { backup: None })
        );
        assert_eq!(
            parse(&["migrate", "legacy", "--apply", "--backup", "/tmp/backup"].map(Into::into)),
            Ok(Command::Migrate {
                backup: Some(Path::new("/tmp/backup"))
            })
        );
        assert_eq!(
            parse(&["migrate".into(), "homeio".into()]),
            Ok(Command::Migrate { backup: None })
        );
        assert_eq!(
            parse(&["migrate", "homeio", "--apply", "--backup", "/tmp/backup"].map(Into::into)),
            Ok(Command::Migrate {
                backup: Some(Path::new("/tmp/backup")),
            })
        );
    }

    #[test]
    fn refuses_unknown_arguments_and_invalid_combinations() {
        for args in [
            &["--unknown"][..],
            &["serve"],
            &["--version", "--unknown"],
            &["-h", "-V"],
            &["migrate", "homeio", "--unknown"],
            &["migrate", "other"],
        ] {
            let args: Vec<_> = args.iter().map(OsString::from).collect();
            assert!(parse(&args).is_err(), "{args:?}");
        }
    }
}
