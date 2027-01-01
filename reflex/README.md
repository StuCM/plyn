# Reflex

Reflex is a modified version of [Płyń](https://github.com/plyn-tv/plyn), changed since December 2026. It is
an unofficial client for Plex on LG webOS, and is not affiliated with Płyń, Plex or LG. The code stays under
GPL-3.0-or-later with upstream's copyright and notices (`LICENSE`, `LICENSING.md`, `THIRD-PARTY-NOTICES.md`).
Please do not report Reflex's bugs to Płyń.

## How it stays easy to update

- `main` is an exact copy of upstream. All work is on `reflex`.
- Anything new is separate and only laid over upstream. An upstream file gets a call into ours, never our
  logic. Upstream's files are not moved, renamed or restructured.
- In an upstream file, only add: a line or a word. Theirs is not rewritten or reordered, and our `use`,
  match arm or list entry has a line of its own.
- Where one of their counts must rise, write their number plus ours (`20 + 1`) and keep their message.
- Our tests and list additions sit beside upstream's, in files of ours. What Reflex changes is behind a
  switch that boot turns on, so upstream's tests run as they are and grade upstream's behaviour.
- New code of ours goes in `reflex.rs` or `reflex/` beside what it joins.
- Upstream has one slot for our pages: `Reflex(OwnTab)` in `AppArg`, `HomeTab` and `Pill`. A new page is a
  variant in `rust-modules/ui/src/reflex.rs`, its label, mount and tests in `rust-modules/screens/src/registry/reflex.rs`,
  and its place on the bar in `rust-modules/src/app/reflex.rs`. Upstream's files gain only the new screen's
  `mod` line in `screens/src/lib.rs` and its name on our `use` line in `registry.rs`.
- The name goes on during the build (`reflex/brand.py`), so the committed text stays upstream's.

## What it changes so far

| Change | Where |
|---|---|
| App id, title, icon, splash; upstream's update check is off | `ci/flavor.py`, `ci/install-identities.json`, `Makefile`, `pkg/reflex/`, `rust-modules/base/src/paths.rs` |
| Peach accent, white outline on the focused tile | `rust-modules/ui/src/theme.rs`, `rust-modules/gfx/src/shaders/fs_img.frag` |
| A 4K file is played as it is or refused, never converted | `rust-modules/media/src/route/four_k.rs`, switched on in `rust-modules/src/app/boot.rs` |
| A quality per film: which file and ceiling each size plays, and what is remembered | `rust-modules/media/src/route/film_quality.rs`, `decision_film_quality.rs` |
| Quality button on the film page | `rust-modules/appkit/src/quality_list.rs`, `screens/src/detail/hero/own_pills.rs`, `screens/src/versions_panel/quality.rs`, `src/app/reflex.rs` (`pick_size`), hooks in `screens/src/detail/hero.rs`, `detail/mod.rs`, `registry.rs`, `src/app/content.rs` |
| A film held in two libraries of one server (HD and 4K, say): *Also available* and the Quality list on either page offer the other copy, and picking its size opens that copy's page on it | `rust-modules/appkit/src/quality_list.rs`, `screens/src/detail/hero/own_pills.rs`, hooks in `screens/src/detail/mod.rs`, `data/src/metadata.rs` |
| *Also available* names the servers, and a row shows the best file there | `rust-modules/appkit/src/server_names.rs`, `screens/src/detail/hero/own_pills.rs`, hooks in `screens/src/alt_sources.rs`, `data/src/metadata.rs` |
| Shorter top bar (no Videos or Live TV); a library's three pages as tabs (*Recommended*, *Collections*, *Browse*), opening on *Recommended* | `rust-modules/appkit/src/own_layout.rs`, `screens/src/library/tabs.rs`, `screens/src/library/header/reflex.rs`, `library/recommended/reflex.rs`, `src/app/reflex.rs`, hooks in `screens/src/library/` (`header.rs`, `toolbar.rs`, `mod.rs`, `recommended.rs`), `src/app/chrome.rs`, `content.rs`, `bridge.rs`; tests in `src/app/reflex_tests.rs` |
| A film or show in two libraries, on one server or two, is one entry wherever titles are listed together (two editions in one library stay two); removing it from Continue Watching removes every copy | `rust-modules/data/src/one_title.rs`, hooks in `data/src/stores/deck_group.rs`, `data/src/search.rs`, `data/src/viewstate.rs` |
| Movies and TV Shows: the favourite libraries of a kind as one, each title once. *Browse* is merged page by page as it scrolls, with the place counted from 1 in place of a size. By title it has the letters: one already read to is jumped to, and OK on any other starts the list there, the place counted from 1 again and the header saying *From M*, until the first letter or Back at the top starts it at the beginning (each library's counts, one small read, remembered); *Recommended* folds the rows the servers share. *All libraries* leads the libraries menu, and one library picked there, or opened from Servers, is upstream's grid with its own letters and size. Random, newest-episode and unknown sorts stay one library's | `rust-modules/data/src/browse/reflex.rs` (which libraries, reads), `browse/reflex/walk.rs` (the merge), `browse/reflex/letters.rs`, `browse/reflex/shelves.rs` (rows), `data/src/stores/browse/reflex.rs`, `screens/src/library/menu/reflex.rs`, `library/header/reflex.rs`, `library/rail/reflex.rs`, `src/app/reflex/together.rs` (once a frame), hooks in `data/src/browse/listing_jobs.rs`, `browse/mod.rs`, `browse/view.rs`, `stores/browse.rs`, `watchlist/order.rs`, `plex/src/plex/models.rs`, `screens/src/library/menu.rs`, `draw.rs`, `header.rs`, `rail.rs`, `mod.rs`, `src/app/bridge.rs`; tests beside each and in `src/app/reflex_together_tests.rs` |
| A misheard title: Search shows up to five films and shows that Plex's own search names for the words and a server holds, after the exact matches. Read from the answer upstream's Discover row already gets, so no request more | `rust-modules/data/src/search/reflex.rs`, hooks in `data/src/search.rs`, `search/catalog.rs` |
| Home's own rows: *Continue watching* twice (TV shows, then films), the lists below, one *Recently added*; slim posters with a progress bar and no words under them. Each *Continue watching* row is whole, so neither changes the other: a server's listing is read once, its newest 96 titles of both kinds, where upstream slides a window of 24 | `rust-modules/data/src/pms/own_rows.rs`, `own_deck.rs` (the bound and the read; hooks in `data/src/stores/deck.rs`, `data/src/pms.rs`), hooks in `data/src/pms.rs` (`HubsView`, `commit`), `screens/src/home/mod.rs` (`HomeRowKind::Own` and its arms, `hub_page_cmd`, the row's own margin), `screens/src/registry.rs` (`is_deck`), `src/app/content.rs` |
| Home's own page: the focused title's artwork, logo, facts and summary over the rows, which rest on one line; the two *Continue watching* rows rest higher, to show together; no rotating banner. Upstream's Home is held inside for its keys, paging and menus | `rust-modules/screens/src/home/reflex.rs` (page), `screens/src/registry/reflex.rs` (`mount_home`), chosen by one arm in `screens/src/registry.rs`; tests in `home/reflex/tests.rs`, `src/app/reflex_home_tests.rs`. A row is added in `own_rows.rs` (`of`), in the place it should stand |
| *Top 10 shows today* and *Top 10 films today*, numbered: the first ten of TMDB's daily lists that our servers hold, kept with the lists below and read once a day. Plex's catalog search gives each title's id, once per title. A build without `TMDB_KEY` asks TMDB nothing and shows Plex's own top ten, if it sends one | `rust-modules/plex/src/plex/reflex/tmdb.rs` (reads), `data/src/plex_lists/charts.rs` (ids), `ui/src/reflex/numbers.rs` (the figures, drawn from Inter), key from the repository secret `TMDB_KEY` in `.github/workflows/reflex.yml`; tests beside each |
| Kids tab: films and shows rated for children from every favourite library, by upstream's *Recommended* page | `rust-modules/data/src/kids.rs` (ratings, reads), `screens/src/library/kids.rs` (page), `src/app/reflex/kids.rs` (starts the reads), hooks in `screens/src/library/recommended.rs`, `src/app/bridge.rs`, `content.rs`, and the page slot |
| A PIN to leave Kids: off until set there; a restart or a link comes back to Kids, and so does closing the menu or Settings the PIN opened; a title's page offers no others. *Delete all local data* removes the PIN, the names and the saved Plex lists | `rust-modules/data/src/kids/lock.rs`, `screens/src/library/kids/pin.rs`, `src/app/reflex/kids.rs` (`keep_in`, `keeps_in`), hooks in `data/src/metadata.rs`, `src/app/boot.rs`, `content.rs` |
| Settings > Kids: the children's names, for the Kids page's hello. Kept in one file on the television, erased with all local data; no log, probe, read-back or recording holds one. With the PIN on and a child kept in, Settings closes itself | `rust-modules/data/src/kids/names.rs` (list, limits), `screens/src/settings_kids.rs` (page and row), `screens/src/library/kids/greeting.rs`, `src/app/reflex/kids.rs` (file, `keep_in`), an arm each in `screens/src/family.rs`, `settings.rs`, `registry.rs`, `src/dev/scenarios.rs`, one call each in `src/app/boot.rs`, `recorder.rs`, `input.rs` |
| Servers icon at the end of the bar: the servers, then one server's libraries (favourites or not, Other Videos too), then upstream's grid over the page | `rust-modules/screens/src/servers/` (page), `src/app/reflex.rs` (`over_servers`, `bar_route`, `opening_in_servers`), `assets/icons/server.svg` (upstream's badged server mark without the badge, `tools/readout-glyphs.py`), hooks in `ui/src/icons.rs`, `src/app/content.rs`, `bridge.rs`, and the page slot; tests in `servers/tests.rs`, `src/app/reflex_servers_tests.rs` |
| Plex's Discover lists on Home, between the deck and *Recently added*: *Trending shows*, *Trending films*; only titles our servers hold, looked up by id and kept for a day (`reflex-lists.json`) | `rust-modules/plex/src/plex/reflex.rs` (reads), `data/src/plex_lists.rs` (matching, cache, rows), `data/src/stores/hubs/reflex.rs` (`relist`), `src/app/reflex/lists.rs` (starts the reads), rows placed in `data/src/pms/own_rows.rs`, one call in `src/app/bridge.rs`; tests beside each and in `src/app/reflex_lists_tests.rs`. How an answer is read is a guess until a signed-in television has shown the read-out below |
| Discover tab: for now a read-out of those lists | `rust-modules/screens/src/discover/`, and the page slot |

## Putting it on the TV

    sh reflex/deploy.sh          # newest finished build: download, install, open
    sh reflex/deploy.sh wait     # the same, once the build now running has finished
    TV=lounge sh reflex/deploy.sh

It needs `gh` (signed in), `unzip` and `ares-install` with the TV set up as `tv`. `list`, `open`, `close`, a
build number and a local `.ipk` work too: see the top of the script.

## Building

`.github/workflows/reflex.yml` builds the package on every push to `reflex` and attaches it to the run with
the exact source it was built from and FFmpeg's. By hand, on an ARM Linux or Mac host, in a throwaway checkout:

    python3 reflex/brand.py && make RELEASE=1 FLAVOR=reflex && make ipk RELEASE=1 FLAVOR=reflex

With a TMDB read token (v4) in `TMDB_KEY`, the build has the two Top 10 rows. The token ends up in the
package, so use one made for this. This product uses the TMDB API but is not endorsed or certified by TMDB.
