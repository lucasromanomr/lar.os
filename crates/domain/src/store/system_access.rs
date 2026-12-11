//! Whether a store app asks for powers beyond an ordinary isolated container,
//! judged from its Compose file alone, so listings can mark and filter such
//! apps before anyone opens the install sheet.

use crate::apps::{ComposeFile, Permissions, RenderSettings};

use super::StoreApp;

/// Files root assumed for the check. Store files name `/DATA` themselves, so
/// the server's real root does not change the answer.
const ROOT: &str = "/DATA";

impl StoreApp {
    /// Whether installing the app would grant it system access: the host's
    /// network or processes, privileged mode, Docker, devices, extra kernel
    /// capabilities or folders outside the user's files (see [`Permissions::is_elevated`]).
    /// A file that does not render counts as not asking; the install sheet
    /// reads it again and refuses it there.
    pub fn asks_for_system_access(&self) -> bool {
        let settings = RenderSettings {
            vars: vec![("AppID".into(), self.id.as_str().into())],
            data_root: Some(ROOT.into()),
            ..RenderSettings::default()
        };
        let own_data = format!("{ROOT}/AppData/{}", self.id.as_str());
        ComposeFile::render(&self.compose, &settings)
            .is_ok_and(|file| Permissions::of(&file, &own_data, ROOT).is_elevated())
    }
}

#[cfg(test)]
mod tests {
    use super::super::store_app::tests::app;

    fn with_compose(compose: &str) -> super::StoreApp {
        let mut a = app("demo", "Demo", "Tools");
        a.compose = compose.into();
        a
    }

    #[test]
    fn an_ordinary_app_asks_for_nothing() {
        let a = with_compose(
            "services:\n  web:\n    image: nginx\n    ports: ['8080:80']\n    volumes:\n      - /DATA/AppData/$AppID/config:/config\n      - /DATA/Media:/media\n",
        );
        assert!(!a.asks_for_system_access());
    }

    #[test]
    fn host_network_devices_and_docker_count() {
        for extra in [
            "    network_mode: host\n",
            "    privileged: true\n",
            "    devices: ['/dev/dri:/dev/dri']\n",
            "    volumes: ['/var/run/docker.sock:/var/run/docker.sock']\n",
            "    cap_add: [NET_ADMIN]\n",
        ] {
            let a = with_compose(&format!("services:\n  web:\n    image: nginx\n{extra}"));
            assert!(a.asks_for_system_access(), "{extra}");
        }
    }

    #[test]
    fn a_broken_file_counts_as_not_asking() {
        assert!(!with_compose("services: [").asks_for_system_access());
    }
}
