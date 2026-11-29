//! **The Details page's Seerr rows** (seerr-discover slice; Litefin's `DetailsPage.js`
//! `_loadSeerrRecommendations` and `_loadWatchProviders`): Seerr's recommendations for the title as
//! a poster shelf at the end of the flow, its cards Discover's (`registry::seerr_card`), and the
//! title's streaming services in the chosen country as rows of the rich-metadata table
//! ([`super::about`]).
//!
//! Asked for once per item, only while Seerr is connected (`seerr::live::connected`) and the item
//! is a film or a series with a TMDB id, each behind its Details setting (Seerr recommendations,
//! Show streaming services). A failure, an empty answer or Seerr going away leaves the rows out:
//! the rest of the page never waits for Seerr. Back from a card's page reads that card's title
//! again, so a request filed there shows on it (`seerr_card::Recheck`).
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::catalog::session::UiPrefs;
use crate::metadata::Detail;
use crate::screens::registry::{seerr_card, AppFx, ContentLike, SeerrCall, SeerrReply};
use crate::seerr::models::{Card, MediaKind, WatchProviders};
use crate::ui::card_row::{self, CardRow, TileLabel};
use crate::ui::widgets::{Art, POSTER_RES};
use crate::ui::{Painter, Rect};
use nj_machine::machine::{Effects, Fx, GroupId};

use super::about::MetaRow;
use super::related::LABEL_H;
use super::section::posters;

pub(crate) const SEERR_ELEM_RANGE_START: u32 = 1792;
pub(crate) const SEERR_ELEM_RANGE_END: u32 = 1856;
pub(crate) const SEERR_GROUP: GroupId = GroupId(9);

pub(crate) fn elem(index: usize) -> Option<u32> {
    (index < (SEERR_ELEM_RANGE_END - SEERR_ELEM_RANGE_START) as usize).then_some(SEERR_ELEM_RANGE_START + index as u32)
}

pub(crate) fn locate(key: u32) -> Option<usize> {
    (SEERR_ELEM_RANGE_START..SEERR_ELEM_RANGE_END).contains(&key).then(|| (key - SEERR_ELEM_RANGE_START) as usize)
}

/// What to ask Seerr about `d`: a film or a series, by its TMDB id.
pub(crate) fn target(d: &Detail) -> Option<(MediaKind, i64)> {
    let kind = match d.kind.as_str() {
        "movie" => MediaKind::Movie,
        "show" => MediaKind::Series,
        _ => return None,
    };
    Some((kind, d.tmdb.trim().parse::<i64>().ok().filter(|n| *n > 0)?))
}

/// The table rows for `providers` in `region`: the subscription services, then those selling it.
pub(crate) fn watch_rows(providers: &[WatchProviders], region: &str) -> Vec<MetaRow> {
    use nj_platform::i18n::msg;
    let (stream, buy) = crate::seerr::models::providers_in(providers, region);
    [MetaRow { label: msg::details_watch_stream(), chips: stream }, MetaRow { label: msg::details_watch_buy(), chips: buy }]
        .into_iter().filter(|r| !r.chips.is_empty()).collect()
}

pub(crate) struct SeerrRows {
    /// The item the rows were asked for.
    subject: Option<(crate::catalog::ServerId, String)>,
    cards: Vec<Card>,
    providers: Vec<WatchProviders>,
    recs: Option<Receiver<SeerrReply>>,
    title: Option<Receiver<SeerrReply>>,
    /// The item was asked about (Seerr may connect after the page landed).
    asked: bool,
    /// The card OK last opened, and its title read again once that page closed.
    pub(crate) opened: Option<usize>,
    recheck: Option<seerr_card::Recheck<usize>>,
    pub(crate) row: CardRow,
}

impl SeerrRows {
    pub(crate) fn new() -> Self {
        Self { subject: None, cards: Vec::new(), providers: Vec::new(), recs: None, title: None, asked: false, opened: None,
            recheck: None, row: CardRow::new() }
    }

    /// The page is on top again: read the card OK opened again, while Seerr is connected.
    pub(crate) fn uncovered<H: ContentLike>(&mut self, connected: bool, fx: &mut Effects<'_, H>) {
        if let Some(card) = self.opened.take().filter(|_| connected).and_then(|i| self.cards.get(i).map(|c| (i, c))) {
            self.recheck = Some(seerr_card::Recheck::ask(card.0, card.1, fx));
        }
    }

    /// The recommendations shelf's cards: none while the setting is off or Seerr is not connected.
    pub(crate) fn cards(&self, prefs: &UiPrefs, connected: bool) -> &[Card] {
        if connected && !prefs.seerr_recommendations_off { &self.cards[..self.cards.len().min(elem_cap())] } else { &[] }
    }

    /// The streaming rows for the table: none while Show streaming services is off.
    pub(crate) fn watch(&self, prefs: &UiPrefs, connected: bool) -> Vec<MetaRow> {
        if connected && prefs.watch_providers { watch_rows(&self.providers, prefs.watch_region()) } else { Vec::new() }
    }

    /// **Follow the page's item**: a new one forgets the old rows; once Seerr is connected the item
    /// is asked about once, for what its settings show; then any answer that is in is taken.
    /// Answers whether a row landed.
    ///
    /// No item (`d == None`) is not a new one: the metadata store holds one current item, so a
    /// page pushed over this one takes it away until Back loads it again, and the rows (and a
    /// remote resting on the shelf) must still be here when it does.
    pub(crate) fn update<H: ContentLike>(&mut self, d: Option<&Detail>, prefs: &UiPrefs, connected: bool,
        fx: &mut Effects<'_, H>) -> bool {
        // compared before cloning: the page ticks at loop rate
        if let Some(d) = d.filter(|d| self.subject.as_ref().is_none_or(|(sid, rk)| *sid != d.sid || *rk != d.rk)) {
            *self = Self { subject: Some((d.sid, d.rk.clone())), row: self.row, ..Self::new() };
        }
        if !self.asked && connected && d.is_some() {
            self.asked = true;
            if let Some((kind, tmdb_id)) = d.and_then(target) {
                if !prefs.seerr_recommendations_off {
                    let (reply, rx) = mpsc::channel();
                    self.recs = Some(rx);
                    fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Recommendations { kind, tmdb_id }, reply }));
                }
                if prefs.watch_providers {
                    let (reply, rx) = mpsc::channel();
                    self.title = Some(rx);
                    fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Title { kind, tmdb_id }, reply }));
                }
            }
        }
        let mut landed = false;
        if let Some((i, title)) = self.recheck.as_ref().and_then(seerr_card::Recheck::take) {
            self.recheck = None;
            if let (Some(t), Some(card)) = (title, self.cards.get_mut(i)) {
                seerr_card::follow(card, &t);
                landed = true;
            }
        }
        if let Some(reply) = take(&mut self.recs) {
            if let Some(SeerrReply::Cards(Ok(cards))) = reply {
                landed = !cards.is_empty();
                self.cards = cards;
            }
        }
        if let Some(reply) = take(&mut self.title) {
            if let Some(SeerrReply::Title(Ok(t))) = reply {
                landed = !t.watch_providers.is_empty() || landed;
                self.providers = t.watch_providers;
            }
        }
        landed
    }
}

/// A worker's answer once it is in (`Some(None)` for a worker that went away), clearing the slot.
fn take(slot: &mut Option<Receiver<SeerrReply>>) -> Option<Option<SeerrReply>> {
    let reply = match slot.as_ref()?.try_recv() {
        Ok(reply) => Some(reply),
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => None,
    };
    *slot = None;
    Some(reply)
}

fn elem_cap() -> usize {
    (SEERR_ELEM_RANGE_END - SEERR_ELEM_RANGE_START) as usize
}

pub(crate) fn rect(row: &CardRow, index: usize, top: f32, at_drawn: bool) -> Rect {
    let base = card_row::tile_rect(index, posters().margin_x, posters().w + posters().gap, row.scroll_x(), top + LABEL_H, (posters().w, posters().h));
    if at_drawn { base.scaled(row.scale(index)) } else { base.scaled(posters().focus_scale()) }
}

/// The shelf: Related's heading and pitch over Seerr cards.
pub(crate) fn draw(p: Painter, cards: &[Card], row: &CardRow, top: f32, focused: Option<usize>, measure: &dyn nj_machine::machine::Measure) {
    super::section::heading(p, nj_platform::i18n::msg::details_seerr_recommendations_c(), top - row.lift());
    card_row::strip(p, row, cards.len(), focused.map_or(-1, |i| i as i32), top + LABEL_H, (posters().w, posters().h),
        posters().w + posters().gap, &posters(), crate::ui::consts::SCR_W,
        |i| Art::Thumb { sid: crate::seerr::ART_SRV, key: cards.get(i).and_then(|c| c.poster.as_deref()).unwrap_or(""), res: POSTER_RES },
        |_| None,
        |i| cards.get(i).map_or_else(TileLabel::default, |c| TileLabel::titled(&c.title, &c.year)),
        |p, i, x, focused| {
            let Some(card) = cards.get(i) else { return };
            let s = if focused { row.scale(i) * crate::ui::press::scale() } else { row.scale(i) };
            let r = Rect::new(x, top + LABEL_H, posters().w, posters().h).scaled(s);
            crate::ui::widgets::seerr_marks(p, r, seerr_card::kind_word(card.kind), card.kind == MediaKind::Series,
                seerr_card::mark(card.status));
        },
        measure);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seerr_key_round_trips_and_the_range_is_its_own() {
        for i in 0..64 {
            assert_eq!(locate(elem(i).unwrap()), Some(i));
        }
        assert_eq!(elem(64), None);
        assert_eq!(SEERR_ELEM_RANGE_START, super::super::collection::COLLECTION_ELEM_RANGE_END);
        assert!(SEERR_ELEM_RANGE_END <= super::super::FIRST_ITEM_ELEM);
    }

    /// Only a film or a series with a TMDB id is asked about.
    #[test]
    fn only_a_film_or_a_series_with_a_tmdb_id_is_a_target() {
        let d = |kind: &str, tmdb: &str| Detail { kind: kind.into(), tmdb: tmdb.into(), ..Default::default() };
        assert_eq!(target(&d("movie", "603")), Some((MediaKind::Movie, 603)));
        assert_eq!(target(&d("show", "1399")), Some((MediaKind::Series, 1399)));
        assert_eq!(target(&d("episode", "62085")), None);
        assert_eq!(target(&d("movie", "")), None);
        assert_eq!(target(&d("movie", "tt0133093")), None);
    }

    /// The services shown are the chosen country's, subscription first, never another's.
    #[test]
    fn the_streaming_rows_are_the_chosen_countrys() {
        use crate::seerr::models::WatchProvider;
        let p = |id, name: &str, prio| WatchProvider { id, name: name.into(), display_priority: prio };
        let all = vec![
            WatchProviders { region: "US".into(), flatrate: vec![p(1, "sstream-b", 2), p(2, "sstream-a", 1)], buy: vec![p(3, "sbuy", 1)] },
            WatchProviders { region: "PL".into(), flatrate: vec![p(4, "sstream-pl", 1), p(4, "sstream-pl", 1)], buy: vec![] },
        ];
        let us = watch_rows(&all, "US");
        assert_eq!(us.iter().map(|r| r.chips.clone()).collect::<Vec<_>>(), [vec!["sstream-a", "sstream-b"], vec!["sbuy"]]);
        let pl = watch_rows(&all, "PL");
        assert_eq!(pl.len(), 1, "a country with nothing to buy has no Buy row");
        assert_eq!(pl[0].chips, ["sstream-pl"], "each service once");
        assert!(watch_rows(&all, "DE").is_empty(), "another country's services are never shown instead");
    }
}
