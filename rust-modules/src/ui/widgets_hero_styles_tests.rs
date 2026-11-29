//! home-layouts slice: the hero ground and its focus in each Hero Style. The default style draws
//! exactly what every build before it drew; each other one reaches the draw.

use super::*;
use crate::ui::draw_census::capture;
use crate::ui::landing_hero::{Geom, Style, BANNER_BORDER};

const ART: [HeroArt; 1] = [HeroArt { tex: 1, size: (1280.0, 720.0), zoom: 1.0, a: 1.0 }];

fn styles() -> Vec<Geom> {
    [Style::Banner, Style::SemiImmersive, Style::Immersive, Style::ImmersivePerformance].into_iter()
        .flat_map(|s| [Geom::of(s, false), Geom::of(s, true)]).collect()
}

/// Immersive (Performance) at full height draws the ground and the band of every build before it,
/// call for call, at every vignette level and with the BlurHash fill.
#[test]
fn the_default_style_draws_todays_hero() {
    let _serial = nj_base::testlock::serial();
    let g = Geom::of(Style::ImmersivePerformance, false);
    for dress in [HeroDress::default(), HeroDress { fill: None, vignette: 70 }, HeroDress { fill: Some([[0.5; 3]; 4]), vignette: 0 }] {
        assert_eq!(capture(|| hero_backdrop_styled(Painter::recording(), &ART, dress, &g)),
            capture(|| hero_backdrop_dressed(Painter::recording(), &ART, dress)), "{dress:?}");
    }
    for band in [0.0, 0.5, 1.0] {
        assert_eq!(capture(|| hero_band_in(Painter::recording(), band, &g)), capture(|| hero_band(Painter::recording(), band)));
    }
}

/// Every other style lays its picture in its own box and nothing of its ground below the art's
/// end; the banner draws its card round the slide and, focused, its accent border round the card,
/// with no glow; the others glow over their own slide's height.
#[test]
fn each_hero_style_reaches_the_draw() {
    let _serial = nj_base::testlock::serial();
    for g in styles().into_iter().filter(|g| !g.is_default()) {
        let ground = capture(|| hero_backdrop_styled(Painter::recording(), &ART, HeroDress { fill: None, vignette: 70 }, &g));
        assert!(!ground.is_empty(), "{:?} {}", g.style, g.compact);
        assert!(ground.iter().all(|(_, r)| r.y + r.h <= g.art_end() + BANNER_BORDER + 0.01), "{:?} {}: nothing below the art",
            g.style, g.compact);
        assert!(ground.iter().any(|(_, r)| r.x <= g.art.x + 0.01 && r.w >= g.art.w - 0.01), "{:?} {}: the picture's box",
            g.style, g.compact);
        let band = capture(|| hero_band_in(Painter::recording(), 1.0, &g));
        if g.style == Style::Banner {
            let card = g.slide.inset(-BANNER_BORDER);
            assert!(ground.iter().any(|(_, r)| *r == g.slide), "the banner's black inside its border");
            assert!(ground.iter().all(|(_, r)| r.x >= g.slide.x - 0.01 && r.y >= g.slide.y - 0.01),
                "and nothing on its border at rest, which shows the page's ground");
            assert!(band.iter().any(|(_, r)| *r == card), "its focus border round the card");
            assert_eq!(capture(|| hero_band_in(Painter::recording(), 0.0, &g)).len(), 1, "at rest only its rim");
        } else {
            assert!(band.iter().all(|(_, r)| r.y + r.h <= g.slide.y + g.slide.h), "{:?}: the glow stays on its slide", g.style);
        }
    }
}
