//! **The local UI preferences as Settings rows** - one declarative table, [`UI_PREF_ROWS`], read
//! by every category page: a row lists itself on its category's page (which the root then lists),
//! a Choice row opens the shared picker (`SettingsPage::Picker(PickerKind::Ui(key))`), and a Toggle
//! row flips in place. Both write through `PreferenceCmd::Ui`, whose executor finds the row here
//! by its key. The recipe for a new setting is `catalog::session::ui_prefs`'s module doc.
//!
//! Not a screen: shared vocabulary, named through `super::` like `family`.
use std::sync::mpsc::{self, Receiver};

use crate::catalog::session::{TimeFormat, UiPrefs};
use crate::ui::form::RowKind;
use crate::ui::table::Row;
use nj_platform::i18n::msg;

use super::family::{PickerKind, SettingsCategory, SettingsPage};
use super::registry::PreferenceCmd;

/// How a row edits its value. A value is a `u8`: the option's position for a Choice, `0`/`1` for a
/// Toggle.
pub(crate) enum UiPrefKind {
    // no shipped row is a Toggle yet: the pages' Toggle path is exercised by a test table
    #[cfg_attr(not(test), allow(dead_code))]
    Toggle,
    /// The option labels, in [`UiPrefRow::get`]'s order.
    Choice(&'static [fn() -> &'static str]),
}

/// One local setting's row.
pub(crate) struct UiPrefRow {
    /// Stable: the write command names the row by it, a recording hashes its picker by it, and
    /// `nativejelly-settings=picker-<key>` (with `-` for `_`) boots its picker.
    pub(crate) key: &'static str,
    pub(crate) category: SettingsCategory,
    pub(crate) kind: UiPrefKind,
    pub(crate) title: fn() -> &'static str,
    /// The row's description, which a Choice's picker also shows under its title.
    pub(crate) detail: fn() -> &'static str,
    pub(crate) get: fn(&UiPrefs) -> u8,
    pub(crate) set: fn(&mut UiPrefs, u8),
}

/// Every local setting, in the order each category page lists its own.
pub(crate) static UI_PREF_ROWS: &[UiPrefRow] = &[UiPrefRow {
    key: "time_format",
    category: SettingsCategory::Display,
    kind: UiPrefKind::Choice(&[msg::settings_time_format_h24, msg::settings_time_format_h12, msg::settings_time_format_none]),
    title: msg::settings_time_format,
    detail: msg::settings_time_format_detail,
    get: |p| TimeFormat::LADDER.iter().position(|f| *f == p.time_format).unwrap_or(0) as u8,
    set: |p, v| p.time_format = TimeFormat::LADDER.get(v as usize).copied().unwrap_or_default(),
}];

/// The production row named `key`.
pub(crate) fn row(key: &str) -> Option<&'static UiPrefRow> {
    UI_PREF_ROWS.iter().find(|r| r.key == key)
}

/// `table`'s rows for `category`, with each row's position in `table` (its focus key's offset).
pub(crate) fn rows_in(table: &'static [UiPrefRow], category: SettingsCategory) -> impl Iterator<Item = (usize, &'static UiPrefRow)> {
    table.iter().enumerate().filter(move |(_, r)| r.category == category)
}

impl UiPrefRow {
    pub(crate) fn choice(&self) -> Option<&'static [fn() -> &'static str]> {
        match self.kind {
            UiPrefKind::Choice(options) => Some(options),
            UiPrefKind::Toggle => None,
        }
    }

    /// What activating the row does: open its picker, or flip it in place.
    pub(crate) fn activation(&self) -> RowKind<SettingsPage> {
        match self.kind {
            UiPrefKind::Choice(_) => RowKind::Nav(SettingsPage::Picker(PickerKind::Ui(self.key))),
            UiPrefKind::Toggle => RowKind::Toggle,
        }
    }

    /// The row as a category page draws it over `prefs`: a Choice reads out its option, a Toggle
    /// is a switch.
    pub(crate) fn table_row(&self, prefs: &UiPrefs) -> Row {
        let value = (self.get)(prefs);
        let row = Row::new((self.title)()).detail((self.detail)());
        match self.kind {
            UiPrefKind::Choice(options) => row.value(options.get(value as usize).map_or("", |label| label())),
            UiPrefKind::Toggle => row.toggle(value != 0),
        }
    }
}

/// A Toggle row's write in flight: the page shows the flipped value until the receipt lands, then
/// whatever the session holds (the new value once durable, the old one after a failure).
#[derive(Default)]
pub(crate) struct UiWrite {
    pending: Option<(&'static str, u8, Receiver<bool>)>,
}

impl UiWrite {
    /// Flip `row` over `prefs` and answer the write to send.
    pub(crate) fn toggle(&mut self, row: &'static UiPrefRow, prefs: &UiPrefs) -> PreferenceCmd {
        let value = u8::from((row.get)(&self.shown(prefs, row)) == 0);
        let (reply, receipt) = mpsc::channel();
        self.pending = Some((row.key, value, receipt));
        PreferenceCmd::Ui { key: row.key, value, reply }
    }

    /// `prefs` with the pending value of `row` applied.
    pub(crate) fn shown(&self, prefs: &UiPrefs, row: &UiPrefRow) -> UiPrefs {
        let mut shown = prefs.clone();
        if let Some((key, value, _)) = &self.pending {
            if *key == row.key {
                (row.set)(&mut shown, *value);
            }
        }
        shown
    }

    /// Did the pending write's receipt land (or its sender go away) since the last poll?
    pub(crate) fn poll(&mut self) -> bool {
        let landed = self.pending.as_ref()
            .is_some_and(|(_, _, receipt)| !matches!(receipt.try_recv(), Err(mpsc::TryRecvError::Empty)));
        if landed {
            self.pending = None;
        }
        landed
    }

    /// The pending write's key and value, for a page's logical state.
    pub(crate) fn pending(&self) -> Option<(&'static str, u8)> {
        self.pending.as_ref().map(|(key, value, _)| (*key, *value))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A table with a Toggle beside a Choice, for the pages' Toggle path (the shipped table has
    /// no Toggle yet). It edits the time format, so it needs no field of its own.
    pub(crate) static TEST_ROWS: &[UiPrefRow] = &[
        UiPrefRow {
            key: "time_format",
            category: SettingsCategory::Display,
            kind: UiPrefKind::Choice(&[msg::settings_time_format_h24, msg::settings_time_format_h12, msg::settings_time_format_none]),
            title: msg::settings_time_format,
            detail: msg::settings_time_format_detail,
            get: |p| TimeFormat::LADDER.iter().position(|f| *f == p.time_format).unwrap_or(0) as u8,
            set: |p, v| p.time_format = TimeFormat::LADDER.get(v as usize).copied().unwrap_or_default(),
        },
        UiPrefRow {
            key: "test_clock_hidden",
            category: SettingsCategory::Details,
            kind: UiPrefKind::Toggle,
            title: msg::settings_time_format_none,
            detail: msg::settings_time_format_detail,
            get: |p| u8::from(p.time_format == TimeFormat::None),
            set: |p, v| p.time_format = if v != 0 { TimeFormat::None } else { TimeFormat::H24 },
        },
    ];

    #[test]
    fn every_key_is_unique_and_every_choice_round_trips() {
        for (i, r) in UI_PREF_ROWS.iter().enumerate() {
            assert!(UI_PREF_ROWS.iter().skip(i + 1).all(|o| o.key != r.key), "{} is listed twice", r.key);
            assert!(r.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}: a key is snake_case", r.key);
            let n = r.choice().map_or(2, |o| o.len());
            for v in 0..n as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{} value {v}", r.key);
            }
            assert_eq!((r.get)(&UiPrefs::default()), 0, "{}: the default is the first option", r.key);
        }
    }

    #[test]
    fn the_time_format_row_reads_out_its_option_and_opens_its_picker() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let r = row("time_format").expect("the time format row");
        assert_eq!(r.category, SettingsCategory::Display);
        assert_eq!(r.activation(), RowKind::Nav(SettingsPage::Picker(PickerKind::Ui("time_format"))));
        let mut p = UiPrefs::default();
        assert_eq!(r.table_row(&p).value.as_deref(), Some("24-hour"));
        p.time_format = TimeFormat::None;
        assert_eq!(r.table_row(&p).value.as_deref(), Some("Hide"));
        assert_eq!(r.table_row(&p).label, "Time format");
    }

    #[test]
    fn a_toggle_shows_its_flip_until_the_receipt_lands() {
        let toggle = &TEST_ROWS[1];
        let prefs = UiPrefs::default();
        let mut write = UiWrite::default();
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(false));
        let PreferenceCmd::Ui { key, value, reply } = write.toggle(toggle, &prefs) else { panic!("a Ui write") };
        assert_eq!((key, value), ("test_clock_hidden", 1));
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(true), "shown flipped at once");
        assert!(!write.poll(), "nothing landed yet");
        reply.send(false).unwrap();
        assert!(write.poll());
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(false),
            "a refused write shows the stored value again");
    }
}
