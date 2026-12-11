use super::{AppId, RenderSettings};

/// Facts about this server every install needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallDefaults {
    /// Docker platform name of this machine (`arm64` on the Pi).
    pub arch: String,
    /// User and group the apps' files belong to.
    pub puid: u32,
    pub pgid: u32,
    /// IANA time zone of the server, such as `America/Sao_Paulo`.
    pub tz: String,
    /// The user's files root, which replaces `/DATA` in store files.
    pub files_root: String,
}

impl InstallDefaults {
    /// Variables the store files use, filled in for `app`.
    pub fn vars(&self, app: &AppId) -> Vec<(String, String)> {
        vec![
            ("AppID".into(), app.as_str().into()),
            ("PUID".into(), self.puid.to_string()),
            ("PGID".into(), self.pgid.to_string()),
            ("TZ".into(), self.tz.clone()),
        ]
    }

    /// Rendering for a store file: variables, `/DATA` moved, the given port
    /// moves, and an empty `TZ` filled with the server's zone like `$TZ`.
    pub fn store_render(
        &self,
        app: &AppId,
        port_moves: std::collections::BTreeMap<u16, u16>,
    ) -> RenderSettings {
        RenderSettings {
            vars: self.vars(app),
            data_root: Some(self.files_root.clone()),
            port_moves,
            fill_empty: vec![("TZ".into(), self.tz.clone())],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_app_owner_and_zone() {
        let d = InstallDefaults {
            arch: "arm64".into(),
            puid: 1000,
            pgid: 100,
            tz: "UTC".into(),
            files_root: "/DATA".into(),
        };
        let s = d.store_render(&AppId::parse("x").unwrap(), Default::default());
        assert!(s.vars.contains(&("AppID".into(), "x".into())));
        assert!(s.vars.contains(&("PGID".into(), "100".into())));
        assert_eq!(s.data_root.as_deref(), Some("/DATA"));
        assert_eq!(s.fill_empty, [("TZ".to_owned(), "UTC".to_owned())]);
    }
}
