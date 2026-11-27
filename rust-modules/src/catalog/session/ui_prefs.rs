//! **The local look-and-feel preferences**: one serde struct held as the single `ui_prefs` field
//! of the session's public preferences, so a setting that lives only on this television needs no
//! field, copy or soft parser of its own in `session.rs`.
//!
//! Adding a local setting takes three edits, each in a file of its own:
//!
//! 1. a field on [`UiPrefs`] with `#[serde(deserialize_with = "soft", skip_serializing_if =
//!    "is_default")]` (its type `Default + PartialEq`, the default being what every build before
//!    it did, so an absent key is that default and no migration is needed);
//! 2. a row in `screens::ui_pref_rows::UI_PREF_ROWS`: its stable key, its Settings category,
//!    Toggle or Choice with the option labels, and the get/set functions over this struct;
//! 3. its strings in every `locales/<lang>/` catalog (`settings_categories.json` holds the first).
//!
//! The category page lists the row, a Choice row opens the shared picker, and the write goes
//! through `PreferenceCmd::Ui` to [`save`]. Readers take `session::peek().ui_prefs`.
//!
//! shortcut: signed out, `peek` is a default session (a cleared record keeps only the language,
//! `session_of`), so the sign-in pages read the defaults until the next sign-in; carry `ui_prefs`
//! through `ReadState::Cleared` and the revoked cache if a local setting must hold there.
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Every local preference. Each field is omitted at its default, so a session that never changed
/// one serializes exactly as before this struct existed. Unknown keys (a field a newer build
/// added) ride in `extensions` and are written back unchanged.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct UiPrefs {
    /// How the rail clock, the player clock and "Ends at" show the time.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) time_format: TimeFormat,
    #[serde(flatten)]
    pub(crate) extensions: BTreeMap<String, Value>,
}

impl UiPrefs {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The clock's format. `H24` is what every build before the setting drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TimeFormat {
    #[default]
    H24,
    H12,
    /// No clock and no "Ends at".
    None,
}

impl TimeFormat {
    /// Every option, in the order the picker lists them.
    pub(crate) const LADDER: [Self; 3] = [Self::H24, Self::H12, Self::None];

    /// A minute of the day as this format writes it: `13:06`, `1:06 PM`, or nothing.
    pub(crate) fn clock(self, minute_of_day: u32) -> Option<String> {
        let m = minute_of_day % (24 * 60);
        let (h, min) = (m / 60, m % 60);
        match self {
            Self::H24 => Some(format!("{h:02}:{min:02}")),
            Self::H12 => {
                let suffix = if h < 12 {
                    nj_platform::i18n::msg::settings_time_format_am()
                } else {
                    nj_platform::i18n::msg::settings_time_format_pm()
                };
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                Some(format!("{h12}:{min:02} {suffix}"))
            }
            Self::None => None,
        }
    }
}

/// An unreadable value costs that one preference, never the session.
pub(super) fn soft<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let Ok(v) = Value::deserialize(d) else { return Ok(T::default()) };
    Ok(serde_json::from_value(v).unwrap_or_default())
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Apply `edit` to the stored preferences through the session's write door. True once the write
/// is durable; a failed write leaves the stored value (and so every reader) as it was.
pub(crate) fn save(edit: impl FnOnce(&mut UiPrefs)) -> bool {
    super::update_with_outcome(|current| {
        let mut next = current.clone();
        edit(&mut next.ui_prefs);
        Some(next)
    })
    .is_some_and(|write| matches!(write.classify(), super::async_persistence::CompletionOutcome::Durable(_)))
}

#[cfg(test)]
mod tests {
    use super::super::{join_canonical, public_session, split_canonical, Session};
    use super::*;

    #[test]
    fn the_default_is_omitted_and_a_missing_key_is_the_default() {
        assert!(!serde_json::to_string(&Session::default()).unwrap().contains("ui_prefs"));
        let (public, _) = split_canonical(&Session::default()).unwrap();
        assert!(public.preferences.get("ui_prefs").is_none());
        let s: Session = serde_json::from_str("{}").unwrap();
        assert_eq!(s.ui_prefs, UiPrefs::default());
        assert_eq!(s.ui_prefs.time_format, TimeFormat::H24, "the household's 24-hour clock");
    }

    #[test]
    fn a_non_default_value_round_trips_through_every_door() {
        for format in TimeFormat::LADDER {
            let mut s = Session::default();
            s.ui_prefs.time_format = format;
            let (public, protected) = split_canonical(&s).unwrap();
            for restored in [join_canonical(&public, &protected).unwrap(), public_session(&public),
                serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()] {
                assert_eq!(restored.ui_prefs.time_format, format);
            }
            let written = public.preferences.get("ui_prefs").is_some();
            assert_eq!(written, format != TimeFormat::H24, "{format:?}: only a change is written");
        }
    }

    /// A malformed value costs that preference alone; an unknown key (a newer build's field)
    /// survives a rewrite by this one.
    #[test]
    fn a_bad_value_softens_and_an_unknown_key_is_kept() {
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"time_format":"sundial","theme":"x"}}"#).unwrap();
        assert_eq!(s.ui_prefs.time_format, TimeFormat::H24);
        assert_eq!(s.ui_prefs.extensions.get("theme"), Some(&Value::from("x")));
        let (public, protected) = split_canonical(&s).unwrap();
        assert_eq!(public.preferences["ui_prefs"]["theme"], "x");
        assert_eq!(join_canonical(&public, &protected).unwrap().ui_prefs, s.ui_prefs);
        for raw in ["null", "42", "\"h12\"", "[1]"] {
            let s: Session = serde_json::from_str(&format!(r#"{{"ui_prefs":{raw},"auto_sign_in":true}}"#)).unwrap();
            assert_eq!(s.ui_prefs, UiPrefs::default(), "{raw}");
            assert!(s.auto_sign_in, "{raw}: the neighbouring preference survives");
        }
    }

    #[test]
    fn the_clock_formats_each_way() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let at = |h: u32, m: u32| h * 60 + m;
        assert_eq!(TimeFormat::H24.clock(at(0, 0)).as_deref(), Some("00:00"));
        assert_eq!(TimeFormat::H24.clock(at(9, 5)).as_deref(), Some("09:05"));
        assert_eq!(TimeFormat::H24.clock(at(13, 6)).as_deref(), Some("13:06"));
        assert_eq!(TimeFormat::H24.clock(at(23, 59)).as_deref(), Some("23:59"));
        assert_eq!(TimeFormat::H24.clock(at(24, 1)).as_deref(), Some("00:01"), "a day wraps");
        assert_eq!(TimeFormat::H12.clock(at(0, 0)).as_deref(), Some("12:00 AM"), "midnight");
        assert_eq!(TimeFormat::H12.clock(at(0, 30)).as_deref(), Some("12:30 AM"));
        assert_eq!(TimeFormat::H12.clock(at(9, 5)).as_deref(), Some("9:05 AM"));
        assert_eq!(TimeFormat::H12.clock(at(12, 0)).as_deref(), Some("12:00 PM"), "noon");
        assert_eq!(TimeFormat::H12.clock(at(13, 6)).as_deref(), Some("1:06 PM"));
        assert_eq!(TimeFormat::H12.clock(at(23, 59)).as_deref(), Some("11:59 PM"));
        assert_eq!(TimeFormat::None.clock(at(13, 6)), None, "hidden");
    }

    /// The write door: the stored value moves only once the write is durable.
    #[test]
    fn a_ui_preference_is_stored_only_by_a_durable_write() {
        let _g = nj_base::testlock::serial();
        let session = super::super::TempSession::new("ui-prefs-write");
        assert!(save(|p| p.time_format = TimeFormat::H12));
        assert_eq!(super::super::peek().ui_prefs.time_format, TimeFormat::H12, "readers see it at once");
        assert_eq!(super::super::load().ui_prefs.time_format, TimeFormat::H12, "and it survives a restart");
        let blocker = std::env::temp_dir().join(format!("nj-ui-prefs-blocker-{}", std::process::id()));
        std::fs::write(&blocker, b"x").unwrap();
        super::super::redirect_for_test(Some(blocker.join("auth.json")));
        let failed = save(|p| p.time_format = TimeFormat::None);
        super::super::redirect_for_test(Some(session.path()));
        std::fs::remove_file(blocker).unwrap();
        assert!(!failed, "the write could not land");
        assert_eq!(super::super::load().ui_prefs.time_format, TimeFormat::H12, "a failed write stores nothing");
    }
}
