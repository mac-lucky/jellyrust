//! home-layouts slice: the option types of Litefin's Media Rows Layout and Hero Style
//! (`docs/litefin-settings.md` 2 and 3). The stored names are Litefin's; each default is the Home
//! every build before them drew (Media Rows Layout's is the household's `classic`, Litefin's own
//! default being `modern`).
use serde::{Deserialize, Serialize};

/// Media Rows Layout (`pref:mediaRowsLayout`): how Home's rows draw their cards.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum MediaRowsLayout {
    #[default]
    Classic,
    /// Posters on the poster rows, 16:9 cards on the landscape rows, Litefin's modern card face.
    Modern,
    /// Modern Cards: every row's cards 16:9.
    Expanded,
    /// Every row but My Media posters.
    ModernPosters,
    /// Expanding Posters: a focused poster grows into its 16:9 picture.
    Expanding,
}

impl MediaRowsLayout {
    /// Litefin's picker order.
    pub(crate) const LADDER: [Self; 5] = [Self::Classic, Self::Modern, Self::Expanded, Self::ModernPosters, Self::Expanding];
}

/// Hero Style (`pref:heroCarouselStyle`): which of Litefin's four hero carousels Home opens on.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HeroStyle {
    /// A framed, rounded card inset from the page's edges.
    Banner,
    /// The full-width backdrop above the rows, which start under it.
    SemiImmersive,
    /// The full-width backdrop under the rows, which overlap its foot.
    Immersive,
    /// The backdrop on the right 65%, under the rows (every build before the row).
    #[default]
    ImmersivePerformance,
}

impl HeroStyle {
    /// Litefin's picker order.
    pub(crate) const LADDER: [Self; 4] = [Self::Banner, Self::SemiImmersive, Self::Immersive, Self::ImmersivePerformance];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stored words are Litefin's and the defaults are the Home every build drew.
    #[test]
    fn the_layouts_store_litefins_words_and_default_to_todays_home() {
        fn json<T: Serialize>(v: T) -> String {
            serde_json::to_string(&v).unwrap()
        }
        assert_eq!(json(MediaRowsLayout::ModernPosters), "\"modern-posters\"");
        assert_eq!(json(MediaRowsLayout::Expanded), "\"expanded\"");
        assert_eq!(json(HeroStyle::SemiImmersive), "\"semi-immersive\"");
        assert_eq!(json(HeroStyle::ImmersivePerformance), "\"immersive-performance\"");
        assert_eq!(MediaRowsLayout::default(), MediaRowsLayout::Classic);
        assert_eq!(HeroStyle::default(), HeroStyle::ImmersivePerformance);
        let p = super::super::UiPrefs::default();
        assert!(!p.hero_compact && !p.snap_large_scrolls && !p.backdrops_over_thumbs && !p.force_expandable_posters);
    }
}
