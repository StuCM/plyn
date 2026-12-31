# Reflex

Reflex is a modified version of [Płyń](https://github.com/plyn-tv/plyn), changed since December 2026. It is
an unofficial client for Plex on LG webOS, and is not affiliated with Płyń, Plex or LG. The code stays under
GPL-3.0-or-later with upstream's copyright and notices (`LICENSE`, `LICENSING.md`, `THIRD-PARTY-NOTICES.md`).
Please do not report Reflex's bugs to Płyń.

## How it stays easy to update

- `main` is an exact copy of upstream. All work is on `reflex`.
- A Reflex page is its own module, joined to upstream's by the few lines a new screen needs.
- Upstream's files are not moved, renamed or restructured.
- Reflex's tests are in files of their own. What Reflex changes is behind a switch that boot turns on, so
  upstream's tests run as they are and grade upstream's behaviour.
- The name goes on during the build (`reflex/brand.py`), so the committed text stays upstream's.

## What it changes so far

| Change | Where |
|---|---|
| App id, title, icon, splash; upstream's update check is off | `ci/flavor.py`, `ci/install-identities.json`, `Makefile`, `pkg/reflex/`, `rust-modules/base/src/paths.rs` |
| Peach accent, white outline on the focused tile | `rust-modules/ui/src/theme.rs`, `rust-modules/gfx/src/shaders/fs_img.frag` |
| A 4K file is played as it is or refused, never converted | `rust-modules/media/src/route/four_k.rs`, switched on in `rust-modules/src/app/boot.rs` |
| A quality per film: which file and ceiling each size plays, and what is remembered | `rust-modules/media/src/route/film_quality.rs`, `decision_film_quality.rs` |
| Quality button on the film page | `rust-modules/appkit/src/quality_list.rs`, `screens/src/detail/hero/own_pills.rs`, `screens/src/versions_panel/quality.rs`, hooks in `screens/src/detail/hero.rs`, `detail/mod.rs`, `registry.rs`, `src/app/content.rs` |
| *Also available* names the servers, and a row shows the best file there | `rust-modules/appkit/src/server_names.rs`, `screens/src/detail/hero/own_pills.rs`, hooks in `screens/src/alt_sources.rs`, `data/src/metadata.rs` |
| Shorter top bar (no Videos or Live TV); a library's three pages as tabs, opening on *For you* | `rust-modules/appkit/src/own_layout.rs`, `screens/src/library/tabs.rs`, hooks in `screens/src/library/` (`header.rs`, `toolbar.rs`, `mod.rs`, `recommended.rs`), `src/app/chrome.rs`, `content.rs`, `bridge.rs`; tests in `src/app/own_tabs_tests.rs` |
| A film or show on two servers is one entry in Continue Watching and Search; removing it from Continue Watching removes every copy | `rust-modules/data/src/one_title.rs`, hooks in `data/src/stores/deck_group.rs`, `data/src/search.rs`, `data/src/viewstate.rs` |
| Home's own rows: *Continue watching* (films), *Your next episodes*, one *Recently added* | `rust-modules/data/src/pms/own_rows.rs`, hooks in `data/src/pms.rs` (`HubsView`, `commit`), `screens/src/home/mod.rs`, `screens/src/registry.rs` (`is_deck`), `src/app/content.rs` |
| Kids tab: films and shows rated for children from every favourite library, by upstream's *Recommended* page | `rust-modules/data/src/kids.rs` (ratings, reads), `screens/src/library/kids.rs` (page), `src/app/kids.rs` (starts the reads), hooks in `screens/src/library/recommended.rs`, `tabs.rs`, `screens/src/registry.rs`, `src/app/bridge.rs`, `chrome.rs`, `content.rs` |
| A PIN to leave Kids: off until set there; a restart or a link comes back to Kids; a title's page offers no others | `rust-modules/data/src/kids/lock.rs`, `screens/src/library/kids/pin.rs`, `src/app/kids.rs` (`keep_in`, `keeps_in`), hooks in `data/src/metadata.rs`, `src/app/boot.rs`, `content.rs` |
| Discover tab (empty for now) | `rust-modules/screens/src/discover/` |

## Building

`.github/workflows/reflex.yml` builds the package on every push to `reflex` and attaches it to the run with
the exact source it was built from and FFmpeg's. By hand, on an ARM Linux or Mac host, in a throwaway checkout:

    python3 reflex/brand.py && make RELEASE=1 FLAVOR=reflex && make ipk RELEASE=1 FLAVOR=reflex
