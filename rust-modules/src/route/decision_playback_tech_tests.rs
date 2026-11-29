//! playback-tech slice: MP2 Audio Force State at the route planner (`docs/litefin-settings.md` 7).
use super::*;
use crate::catalog::session::{ForceState, UiPrefs};
use nj_platform::devcaps::Caps;

/// MP2 direct-plays, converted to AC-3 on the television, only under Enable, in Auto and Force
/// Direct Play alike, and only where the converter loaded; Auto and Disable leave it to the server,
/// which is what every build did.
#[test]
fn mp2_direct_plays_only_under_enable() {
    let converter = Caps { audio_converter: true, ..Caps::assumed() };
    for (state, plays) in [(ForceState::Auto, false), (ForceState::Enable, true), (ForceState::Disable, false)] {
        let prefs = UiPrefs { force_mp2: state, ..UiPrefs::default() };
        let caps = crate::catalog::capabilities::with_forces(converter.clone(), &prefs);
        let bare = crate::catalog::capabilities::with_forces(Caps::assumed(), &prefs);
        for mode in [DirectPlayMode::Auto, DirectPlayMode::Forced] {
            assert_eq!(audio_direct_plays_with(&caps, mode, "mp2", 2), plays, "{state:?} {mode:?}");
            assert!(!audio_direct_plays_with(&bare, mode, "mp2", 2), "{state:?} {mode:?}: no converter, no MP2");
            assert!(audio_direct_plays_with(&caps, mode, "ac3", 6), "{state:?} {mode:?}: AC-3 is untouched");
        }
    }
    assert_eq!(crate::catalog::capabilities::with_forces(converter.clone(), &UiPrefs::default()), converter,
        "Auto leaves the attempt's capabilities as measured");
}
