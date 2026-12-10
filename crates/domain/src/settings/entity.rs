use super::{Accent, Language, ServerName, Theme, Timezone, UpdateChannel, Wallpaper};

/// Preferences kept on the server and shared by every device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub name: ServerName,
    pub language: Language,
    pub theme: Theme,
    pub accent: Accent,
    pub wallpaper: Wallpaper,
    pub timezone: Timezone,
    pub update_channel: UpdateChannel,
    /// Install new versions of the channel on their own, at night (`docs/features/updates.md`).
    pub auto_install_updates: bool,
    pub reduce_transparency: bool,
    pub dock_magnification: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: ServerName::default(),
            language: Language::default(),
            theme: Theme::default(),
            accent: Accent::default(),
            wallpaper: Wallpaper::default(),
            timezone: Timezone::default(),
            update_channel: UpdateChannel::default(),
            auto_install_updates: false,
            reduce_transparency: false,
            dock_magnification: true,
        }
    }
}

/// A partial change: `None` leaves the field as it is. Every value is already valid.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsPatch {
    pub name: Option<ServerName>,
    pub language: Option<Language>,
    pub theme: Option<Theme>,
    pub accent: Option<Accent>,
    pub wallpaper: Option<Wallpaper>,
    pub timezone: Option<Timezone>,
    pub update_channel: Option<UpdateChannel>,
    pub auto_install_updates: Option<bool>,
    pub reduce_transparency: Option<bool>,
    pub dock_magnification: Option<bool>,
}

impl SettingsPatch {
    /// Writes the fields this patch carries over `settings`.
    pub fn apply_to(self, settings: &mut Settings) {
        let Self {
            name,
            language,
            theme,
            accent,
            wallpaper,
            timezone,
            update_channel,
            auto_install_updates,
            reduce_transparency,
            dock_magnification,
        } = self;
        fn set<T>(slot: &mut T, value: Option<T>) {
            if let Some(v) = value {
                *slot = v;
            }
        }
        set(&mut settings.name, name);
        set(&mut settings.language, language);
        set(&mut settings.theme, theme);
        set(&mut settings.accent, accent);
        set(&mut settings.wallpaper, wallpaper);
        set(&mut settings.timezone, timezone);
        set(&mut settings.update_channel, update_channel);
        set(&mut settings.auto_install_updates, auto_install_updates);
        set(&mut settings.reduce_transparency, reduce_transparency);
        set(&mut settings.dock_magnification, dock_magnification);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let s = Settings::default();
        assert_eq!(s.name.as_str(), "LarOS");
        assert_eq!(s.language, Language::PtBr);
        assert_eq!(s.theme, Theme::Auto);
        assert_eq!(s.accent, Accent::Blue);
        assert_eq!(s.wallpaper, Wallpaper::Builtin("default".into()));
        assert_eq!(s.timezone.as_str(), "UTC");
        assert_eq!(s.update_channel, UpdateChannel::Stable);
        assert!(!s.auto_install_updates);
        assert!(!s.reduce_transparency);
        assert!(s.dock_magnification);
    }

    #[test]
    fn patch_changes_only_what_it_carries() {
        let mut s = Settings::default();
        SettingsPatch {
            theme: Some(Theme::Dark),
            dock_magnification: Some(false),
            ..SettingsPatch::default()
        }
        .apply_to(&mut s);
        assert_eq!(s.theme, Theme::Dark);
        assert!(!s.dock_magnification);
        assert_eq!(s.name.as_str(), "LarOS");
        assert_eq!(s.accent, Accent::Blue);

        let before = s.clone();
        SettingsPatch::default().apply_to(&mut s);
        assert_eq!(s, before);
    }
}
