# Reel

A video app written in Rust with [GPUI](https://www.gpui.rs) and the **Glint** component library.
It is a portfolio piece: every screen is built from Glint components, on invented channels and
videos (no real people), and works with no network.

![A walk through Reel: loading skeletons, home, side menu](docs/tour-home.gif)

![Watch, channel, subscriptions, library and theme](docs/tour-screens.gif)

![Home](docs/home.png)

| Channel | Library |
| --- | --- |
| ![Channel](docs/channel.png) | ![Library](docs/library.png) |
| **Subscriptions** | |
| ![Subscriptions](docs/subscriptions.png) | |
| **Playlist** | **Loading skeletons** |
| ![Playlist](docs/playlist.png) | ![Loading](docs/loading.png) |

## Features

- Home grid with category chips, drawn only for what is on screen, with more loading as you scroll
- Search, watch page (player controls, likes, save, description, comments, up next), channel page
  (header, Videos / Playlists / About, sort)
- Subscriptions: followed channels and their newest videos together
- Library: history, Watch later, liked videos, playlists (kept on this PC)
- Side menu: icon rail that opens over the page on hover, or pinned open with the title-bar button (groups for Library and Channels, Show more); page fade transitions, card lift and play cue on
  hover
- Command palette (Ctrl+K), keyboard shortcuts (press `?`), light and dark
- Every screen has a loading skeleton, an empty state and an error state; the title bar's
  Normal / Loading / Empty / Error control forces them on any screen

## Run

Built with [Glint](https://github.com/salah-driwa/glint-ui), which Cargo fetches from GitHub (pinned in `Cargo.toml`). You need Windows and a recent stable Rust.

```powershell
cargo run
```

Useful switches: `--slow` (hold data back to see skeletons), `--light`, `--open <home|watch|channel|subscriptions|library|playlist|search|palette|shortcuts>`.

## Report

**Built:** the screens above, a local library (history, later, likes, playlists, follows), and a
shell with rail, transitions and state preview.

**Glint components used:** `Shell`, `SideNav`, `NavItem`, `TitleBar` (via Shell), `CommandPalette`,
`Dialog`, `Kbd`, `Tabs`, `Button`, `IconButton`, `Avatar`, `Skeleton`, `EmptyState` (`loading::nothing`,
`problem`, `loading::screen`), `Toast`, `Tooltip`, `ScrollView`, `Scrollbar`, `Input`.

**Works (checked by screenshot on sample data):** home, search, watch, channel, subscriptions,
library (all four tabs), playlist, palette, shortcuts, loading skeletons, light mode.

**Untested or unfinished:**
- Hover effects (rail expand, card lift, play cue) and page transitions are in the code but were
  only seen as still frames, not recorded as motion; the two clips in `docs/` were recorded from a scripted tour (`--tour`), so they show the motion.
- Card lift snaps instead of easing (needs a Glint hover component); the look is not yet a full
  "cinematic" theme.
- Empty / Error preview states were not each screenshot-checked on every screen.
- Playlists cannot be renamed; comment replies are not shown; the player is a simulated one.
- Pictures are generated art, not real illustrations or photographs; see `CREDITS.md`.
- The repository still contains optional live-data code (off by default); it needs a private page
  reader that is not included.

## Manual test steps

1. `cargo run`; the home grid appears. Hover a card: it rises and shows a play mark.
2. Hover the left icon rail: it widens with names. Click Library, then the Playlists tab.
3. Click Subscriptions; click a channel avatar; press Subscribe / Subscribed.
4. Open a video: Space pauses, `J`/`L` seek, `T` theatre; like and Save work.
5. In the title bar switch Normal / Loading / Empty / Error on each screen.
6. Press Ctrl+K and type `wood`; press `?` for shortcuts; toggle light / dark.
