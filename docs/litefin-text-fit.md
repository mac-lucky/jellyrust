# Text that has to fit

Read when a string does not fit its line, when you build a `TableView` or a line with two text runs, or when
you write a fit test. The short rule is in `rust-modules/src/ui/CLAUDE.md`: app-owned text never elides in
any language in `i18n::SHIPPED`, server- and user-owned text may.

## Who owns the text

- App-owned: `i18n::msg`, `catalog::languages` names, `Quality::label`. Server- or user-owned: machine names,
  handles, profile names, titles.
- `ui::table` types the owner per slot (`Origin`), and every slot defaults to App. Mark a server slot with
  `Row::server_label`, `Row::server_detail`, `Row::server_value`, `Section::server_header` or
  `Section::server_accessory`. Nothing classifies strings, so a fallback the app invents ("Plex server") is App
  and must not be marked.
- `Section::accessory_app_prefix` declares the app's own lead of a server accessory ("Not reachable" before a
  handle), so that part is still checked.

## What to do when it does not fit

| role | app text | server text |
|---|---|---|
| trailing value | a `*.short` key (`settings.audio.foreign.short`); the picker keeps the long string. Never stack it into the grey sub-line: it would read as a description | elides |
| label, detail, header | rewrite the translation shorter, saying the same in every shipped language | elides |
| prose | wraps | wraps |

Do not shrink or kern text to make it fit. `CAPTION` 24 is the legibility floor at TV distance, and every extra
size costs another glyph cache.

## Alerts and readers

Alert titles, eyebrows and reading text align with `theme::alert::TEXT_ALIGN`. A `DocumentReader` gets no outline and no
key hint of its own.

## Lines with two runs

`ui::fit::two_runs` is the one declared priority. The primary keeps its natural width up to its share of the span
(`ROW_PRIMARY_SHARE`, measured with `HUG_MARGIN`), the secondary gets the rest; when both fit, the secondary takes
exactly its natural width. Table rows use it (label first), and so do section headers against their accessory
(header first, accessory capped at `ACCESSORY_W`). Sequential flows, drop cascades and single-run elisions
(`card_row` headings, hero facts, track names) are left out on purpose; each site says why.

## Fit tests

- Call `TableView::app_fit_failures(frame_w, tag)` on the screen's real builder, for every shipped language, then
  `assert_no_fit_failures`. It keeps the App findings of `TableView::fit_report`.
- It measures with `fontcov::advances::ShippedMeasure`: whole-pixel advances, the way the TV sums them. The simulator's
  fractional advances hide overflows. `ui::fit::HEADROOM` leaves room for the TV's kerning and hinting.
- No fit test covers the pills and crumbs in `app/chrome.rs`, `up_next`, the chapters panel or card-row names such as
  profile names. A green run says nothing about them.
