//! sidebar-features slice: the option types of Litefin's Sidebar Layout, Sidebar Mode, Expanded
//! Sidebar Color, Litefin Logo, Sidebar Back Button and Sidebar Logo Color rows and of the Details
//! page's Show Button Names Tooltip (`docs/litefin-settings.md` 4 and 5). The stored names are
//! Litefin's own values; each default is Litefin's, which is also the rail and the action row every
//! build before these rows drew.
use serde::{Deserialize, Serialize};

/// Sidebar Layout: which of Litefin's five rails the pages wear.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarLayout {
    /// The expanding sidebar with labels and the My Media list.
    Classic,
    /// The expanding sidebar whose Libraries item opens inline.
    Modern,
    /// The 100px icon rail whose names are tooltip pills.
    #[default]
    ModernCollapsed,
    /// Each icon on its own floating plate.
    FloatingButtons,
    /// The nav icons inside one floating capsule.
    FloatingIsland,
}

impl SidebarLayout {
    pub(crate) const LADDER: [Self; 5] = [Self::Classic, Self::Modern, Self::ModernCollapsed, Self::FloatingButtons, Self::FloatingIsland];
}

/// Sidebar Mode: when the rail is on screen and whether it opens.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarMode {
    #[default]
    Shown,
    /// An expanding layout never opens.
    Collapsed,
    /// Off screen until focus moves into it.
    Hidden,
    /// Hidden on detail pages only (Litefin's `mixed`).
    Mixed,
}

impl SidebarMode {
    pub(crate) const LADDER: [Self; 4] = [Self::Shown, Self::Collapsed, Self::Hidden, Self::Mixed];

    /// The rail rests off screen on this page.
    pub(crate) fn hides(self, detail_page: bool) -> bool {
        self == Self::Hidden || (self == Self::Mixed && detail_page)
    }
}

/// Expanded Sidebar Color: the ground of a sidebar that opens, and of a hidden rail while it is
/// revealed. Litefin's five, Follow Theme by default.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarExpanded {
    #[default]
    Theme,
    Black,
    Semi,
    TintedSemi,
    Transparent,
}

impl SidebarExpanded {
    pub(crate) const LADDER: [Self; 5] = [Self::Theme, Self::Black, Self::Semi, Self::TintedSemi, Self::Transparent];
}

/// Litefin Logo: a picture, a Settings or Home control, or nothing.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LogoSettings {
    #[default]
    Visible,
    Settings,
    Home,
    Hidden,
}

impl LogoSettings {
    pub(crate) const LADDER: [Self; 4] = [Self::Visible, Self::Settings, Self::Home, Self::Hidden];
}

/// Sidebar Back Button: Litefin's Desktop & Web Only (none on a television), All Platforms and
/// Disabled.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarBackButton {
    #[default]
    Auto,
    All,
    Disabled,
}

impl SidebarBackButton {
    pub(crate) const LADDER: [Self; 3] = [Self::Auto, Self::All, Self::Disabled];

    /// The rail carries a back control on this television: only All Platforms, as Litefin's Auto
    /// is a pointer desktop's.
    pub(crate) fn shown(self) -> bool {
        self == Self::All
    }
}

/// Sidebar Logo Color: the app tile in its own colours, or the mark in one colour.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarLogoColor {
    #[default]
    IconColors,
    FollowTheme,
    White,
    Black,
}

impl SidebarLogoColor {
    pub(crate) const LADDER: [Self; 4] = [Self::IconColors, Self::FollowTheme, Self::White, Self::Black];
}

/// Show Button Names Tooltip: how an action row names its focused control.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ActionTooltips {
    /// No name; Play and Resume say their word on the control.
    Hidden,
    #[default]
    Floating,
    /// The name on a card.
    Cards,
}

impl ActionTooltips {
    pub(crate) const LADDER: [Self; 3] = [Self::Hidden, Self::Floating, Self::Cards];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::session::{Session, UiPrefs};

    fn names<T: Serialize>(ladder: &[T]) -> Vec<String> {
        ladder.iter().map(|v| serde_json::to_string(v).unwrap().trim_matches('"').to_owned()).collect()
    }

    /// Litefin's stored names, in its pickers' order; every default is Litefin's and none is written.
    #[test]
    fn the_sidebar_features_ladders_are_litefins() {
        assert_eq!(names(&SidebarLayout::LADDER), ["classic", "modern", "modern-collapsed", "floating-buttons", "floating-island"]);
        assert_eq!(names(&SidebarMode::LADDER), ["shown", "collapsed", "hidden", "mixed"]);
        assert_eq!(names(&SidebarExpanded::LADDER), ["theme", "black", "semi", "tinted-semi", "transparent"]);
        assert_eq!(names(&LogoSettings::LADDER), ["visible", "settings", "home", "hidden"]);
        assert_eq!(names(&SidebarBackButton::LADDER), ["auto", "all", "disabled"]);
        assert_eq!(names(&SidebarLogoColor::LADDER), ["icon-colors", "follow-theme", "white", "black"]);
        assert_eq!(names(&ActionTooltips::LADDER), ["hidden", "floating", "cards"]);
        let p = UiPrefs::default();
        assert_eq!((p.sidebar_layout, p.sidebar_mode, p.sidebar_expanded), (SidebarLayout::ModernCollapsed, SidebarMode::Shown,
            SidebarExpanded::Theme));
        assert_eq!((p.logo_settings, p.sidebar_back_button, p.sidebar_logo_color, p.action_tooltips),
            (LogoSettings::Visible, SidebarBackButton::Auto, SidebarLogoColor::IconColors, ActionTooltips::Floating));
        assert!(!p.keep_sidebar_button && !p.collapsed_library_icons && !p.hide_sidebar_library_header);
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// A stored value round-trips; one no picker offers reads as that row's default and costs no
    /// neighbour.
    #[test]
    fn a_sidebar_features_value_round_trips_and_an_unknown_one_softens() {
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"sidebar_layout":"floating-island","sidebar_mode":"mixed",
            "sidebar_expanded":"tinted-semi","logo_settings":"settings","keep_sidebar_button":true,"sidebar_back_button":"all",
            "sidebar_logo_color":"follow-theme","collapsed_library_icons":true,"hide_sidebar_library_header":true,
            "action_tooltips":"cards"}}"#).unwrap();
        let p = &s.ui_prefs;
        assert_eq!((p.sidebar_layout, p.sidebar_mode, p.sidebar_expanded), (SidebarLayout::FloatingIsland, SidebarMode::Mixed,
            SidebarExpanded::TintedSemi));
        assert_eq!((p.logo_settings, p.sidebar_back_button, p.sidebar_logo_color, p.action_tooltips),
            (LogoSettings::Settings, SidebarBackButton::All, SidebarLogoColor::FollowTheme, ActionTooltips::Cards));
        assert!(p.keep_sidebar_button && p.collapsed_library_icons && p.hide_sidebar_library_header);
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(p).unwrap()).unwrap();
        assert_eq!(&back, p);
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"sidebar_layout":"drawer","logo_settings":true,
            "action_tooltips":"bubbles","sidebar_back_button":"all"}}"#).unwrap();
        let p = &s.ui_prefs;
        assert_eq!((p.sidebar_layout, p.logo_settings, p.action_tooltips), (SidebarLayout::ModernCollapsed, LogoSettings::Visible,
            ActionTooltips::Floating));
        assert_eq!(p.sidebar_back_button, SidebarBackButton::All, "a neighbour keeps its value");
    }

    #[test]
    fn sidebar_mode_hides_where_litefin_does_and_only_all_platforms_shows_a_back_control() {
        assert_eq!(SidebarMode::LADDER.map(|m| (m.hides(false), m.hides(true))),
            [(false, false), (false, false), (true, true), (false, true)]);
        assert_eq!(SidebarBackButton::LADDER.map(SidebarBackButton::shown), [false, true, false], "Auto is a pointer desktop's");
    }
}
