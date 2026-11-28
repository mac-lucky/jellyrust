//! osd-features slice: the option type of Litefin's OSD Buttons Location
//! (`docs/litefin-settings.md` 6). The slice's other settings are switches on `UiPrefs` itself.
use serde::{Deserialize, Serialize};

/// OSD Buttons Location: the controls row over the seek row (Litefin's default) or under it.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdButtonsLocation {
    #[default]
    Above,
    Below,
}

impl OsdButtonsLocation {
    pub(crate) const LADDER: [Self; 2] = [Self::Above, Self::Below];
}

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Every setting of the slice reads Litefin's default from an empty record and writes only its
    /// own field.
    #[test]
    fn the_osd_features_defaults_are_litefins_and_each_field_round_trips() {
        let p = UiPrefs::default();
        assert_eq!(p.osd_buttons_location, OsdButtonsLocation::Above);
        assert!(!p.osd_show_favorite && !p.osd_show_info && !p.osd_show_back, "the three Hide switches are on");
        assert!(!p.osd_combine_skip && !p.hover_trickplay && !p.confirm_seek_ok && !p.reset_seek_speed && !p.confirm_exit);
        assert!(!p.scrub_pause_off, "Pause playback while scrubbing is on");
        let json = r#"{"osd_buttons_location":"below","osd_show_favorite":true,"osd_show_info":true,"osd_show_back":true,
            "osd_combine_skip":true,"hover_trickplay":true,"confirm_seek_ok":true,"scrub_pause_off":true,
            "reset_seek_speed":true,"confirm_exit":true}"#;
        let q: UiPrefs = serde_json::from_str(json).unwrap();
        assert_eq!(q.osd_buttons_location, OsdButtonsLocation::Below);
        assert!(q.osd_show_favorite && q.osd_show_info && q.osd_show_back && q.osd_combine_skip && q.hover_trickplay
            && q.confirm_seek_ok && q.scrub_pause_off && q.reset_seek_speed && q.confirm_exit);
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        assert_eq!(back, q);
        assert_eq!(serde_json::to_string(&UiPrefs::default()).unwrap(), "{}", "nothing is written at the defaults");
        let soft: UiPrefs = serde_json::from_str(r#"{"osd_buttons_location":"left"}"#).unwrap();
        assert_eq!(soft.osd_buttons_location, OsdButtonsLocation::Above, "an unknown location reads as the default");
    }
}
