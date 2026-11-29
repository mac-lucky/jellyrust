//! details-features slice: the option types of Litefin's Details Page layout rows
//! (`docs/litefin-settings.md` 4). Each default is Litefin's and the page every build before them
//! drew; the stored names are Litefin's.
use serde::{Deserialize, Serialize};

use super::UiPrefs;

/// Movies & Series Details Layout (`pref:detailsLayout`), and the Seasons & Episodes one.
/// Poster Left is Litefin's default and the page every build drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DetailsLayout {
    #[default]
    #[serde(rename = "posterLeft")]
    PosterLeft,
    #[serde(rename = "posterRight")]
    PosterRight,
    /// Cinematic Backdrop (Centered).
    #[serde(rename = "backdropMinimal")]
    BackdropMinimal,
    /// Cinematic Backdrop (Left Aligned).
    #[serde(rename = "backdropLeft")]
    BackdropLeft,
}

impl DetailsLayout {
    pub(crate) const LADDER: [Self; 4] = [Self::PosterLeft, Self::PosterRight, Self::BackdropMinimal, Self::BackdropLeft];

    /// One of the two cinematic backdrop layouts, which draw no poster and the logo as the title.
    pub(crate) fn cinematic(self) -> bool {
        matches!(self, Self::BackdropMinimal | Self::BackdropLeft)
    }
}

/// Episode Layout (`pref:episodeLayout`): a season's episodes as Litefin's still grid or its list
/// with details, the list every build drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum EpisodeLayout {
    Grid,
    #[default]
    List,
}

impl EpisodeLayout {
    /// Litefin's picker order.
    pub(crate) const LADDER: [Self; 2] = [Self::Grid, Self::List];
}

/// Title and Icon Style (`pref:detailsTitleStyle`) in the poster layouts: the clear logo beside the
/// text title (Litefin's `both`, the page every build drew), the logo alone in the title's place,
/// or the text alone.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TitleStyle {
    #[default]
    Both,
    LogoOnly,
    TextOnly,
}

impl TitleStyle {
    pub(crate) const LADDER: [Self; 3] = [Self::Both, Self::LogoOnly, Self::TextOnly];
}

impl UiPrefs {
    /// The layout a details page wears: an episode's (and a season's) is the Seasons & Episodes
    /// layout, which follows the movies layout until it is picked, as Litefin's unset key does.
    pub(crate) fn details_layout_for(&self, episode: bool) -> DetailsLayout {
        if episode { self.episode_details_layout.unwrap_or(self.details_layout) } else { self.details_layout }
    }

    /// The title style a details page wears: the backdrop layouts always draw the logo alone, as
    /// Litefin's (`_loadLogoAsync`).
    pub(crate) fn title_style_for(&self, episode: bool) -> TitleStyle {
        if self.details_layout_for(episode).cinematic() { TitleStyle::LogoOnly } else { self.title_style }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(v: T) -> String {
        serde_json::to_string(&v).unwrap()
    }

    /// The stored words are Litefin's, every default is the page every build drew, and the
    /// episode layout follows the movies layout until it is picked.
    #[test]
    fn the_layouts_store_litefins_words_and_the_episode_layout_follows_until_picked() {
        assert_eq!(json(DetailsLayout::BackdropMinimal), "\"backdropMinimal\"");
        assert_eq!(json(EpisodeLayout::Grid), "\"grid\"");
        assert_eq!(json(TitleStyle::LogoOnly), "\"logo-only\"");
        let mut p = UiPrefs::default();
        assert_eq!((p.details_layout_for(false), p.details_layout_for(true)), (DetailsLayout::PosterLeft, DetailsLayout::PosterLeft));
        p.details_layout = DetailsLayout::PosterRight;
        assert_eq!(p.details_layout_for(true), DetailsLayout::PosterRight, "follows the movies layout");
        p.episode_details_layout = Some(DetailsLayout::BackdropLeft);
        assert_eq!((p.details_layout_for(false), p.details_layout_for(true)), (DetailsLayout::PosterRight, DetailsLayout::BackdropLeft));
        p.title_style = TitleStyle::TextOnly;
        assert_eq!((p.title_style_for(false), p.title_style_for(true)), (TitleStyle::TextOnly, TitleStyle::LogoOnly),
            "a backdrop layout draws the logo alone");
    }
}
