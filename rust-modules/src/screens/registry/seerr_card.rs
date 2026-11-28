//! **A Seerr card** as Discover and the Details page's Seerr recommendations draw it, and where OK
//! on one goes. Here rather than in either screen because the `sibling` gate keeps one screen
//! family from naming another; both reach it through the registry, as they reach `tile_facts`.
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::screens::registry::{AppFx, ContentArg, ContentLike, SeerrCall, SeerrReply};
use crate::seerr::models::{Card, MediaKind, MediaStatus, Title};
use crate::ui::card_row::{self, RowStyle, TileLabel};
use crate::ui::widgets::{Art, SeerrMark, POSTER_RES};
use crate::ui::Rect;

/// The card's status disc, if it wears one.
pub(crate) fn mark(status: MediaStatus) -> Option<SeerrMark> {
    match status {
        MediaStatus::Available => Some(SeerrMark::Available),
        MediaStatus::PartiallyAvailable => Some(SeerrMark::Partial),
        MediaStatus::Pending | MediaStatus::Processing => Some(SeerrMark::Requested),
        MediaStatus::Unknown | MediaStatus::Blocklisted | MediaStatus::Deleted => None,
    }
}

/// The type pill's word.
pub(crate) fn kind_word(kind: MediaKind) -> &'static std::ffi::CStr {
    match kind {
        MediaKind::Movie => nj_platform::i18n::msg::discover_badge_movie_c(),
        MediaKind::Series => nj_platform::i18n::msg::discover_badge_series_c(),
    }
}

/// **Where OK on a Seerr card goes**: a title Seerr has in the library opens its Jellyfin detail
/// page on the browsed server, anything else the Seerr detail page.
pub(crate) fn open(card: &Card) -> ContentArg {
    match card.in_library() {
        Some(id) => ContentArg::Detail { sid: crate::catalog::current_server(), rk: crate::jf::ids::rating_key(id) },
        None => ContentArg::Seerr { kind: card.kind, tmdb_id: card.tmdb_id },
    }
}

/// Draw one Seerr card at `rect` (scaled by `scale`), its label under it and its marks on it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(p: crate::ui::Painter, card: &Card, rect: Rect, scale: f32, sty: &RowStyle, focused: bool,
    label: TileLabel, measure: &dyn nj_machine::machine::Measure) {
    let art = Art::Thumb { sid: crate::seerr::ART_SRV, key: card.poster.as_deref().unwrap_or(""), res: POSTER_RES };
    card_row::draw_cell(p, art, rect, scale, sty, None, &label, focused, measure);
    crate::ui::widgets::seerr_marks(p, rect, kind_word(card.kind), card.kind == MediaKind::Series, mark(card.status));
}


/// **A card read again once the page it opened closes**: OK may have filed a request on the
/// Seerr detail page, so the screen that drew the card asks Seerr about that title again and
/// takes its status into the card where it is ([`follow`]). Nothing moves; only the card's marks,
/// and where OK on it goes.
pub(crate) struct Recheck<P> {
    pub(crate) at: P,
    rx: Receiver<SeerrReply>,
}

impl<P: Copy> Recheck<P> {
    pub(crate) fn ask<H: ContentLike>(at: P, card: &Card, fx: &mut nj_machine::machine::Effects<'_, H>) -> Self {
        let (reply, rx) = mpsc::channel();
        fx.push(nj_machine::machine::Fx::App(AppFx::SeerrCall { call: SeerrCall::Title { kind: card.kind, tmdb_id: card.tmdb_id }, reply }));
        Self { at, rx }
    }

    /// Once the answer is in: where the card is, and the title as Seerr has it now (`None` for a
    /// read that failed, which leaves the card as it was).
    pub(crate) fn take(&self) -> Option<(P, Option<Title>)> {
        match self.rx.try_recv() {
            Ok(SeerrReply::Title(Ok(t))) => Some((self.at, Some(t))),
            Err(TryRecvError::Empty) => None,
            Ok(_) | Err(TryRecvError::Disconnected) => Some((self.at, None)),
        }
    }
}

/// `card` as Seerr has its title now, when `t` is that title.
pub(crate) fn follow(card: &mut Card, t: &Title) {
    if card.tmdb_id == t.tmdb_id {
        card.status = t.status();
        card.jellyfin_id = t.media.jellyfin_media_id.clone();
    }
}
