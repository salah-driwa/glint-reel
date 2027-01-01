//! The app's frame: three sections, each with its own history of screens, the search box, keys
//! and overlays.

use std::rc::Rc;

use glint::components::actions::IconButton;
use glint::components::button::Size;
use glint::components::data::Kbd;
use glint::components::overlays::{Command, CommandPalette, Dialog, ToastStack};
use glint::components::shell::{Header, PageTransition, Shell};
use glint::prelude::*;
use glint::theme::set_mode;
use gpui::{Focusable as _, deferred, Keystroke, Render, Subscription, WeakEntity};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};

use crate::data;
use crate::images::Pictures;
use crate::library::Library;
use crate::model::{Person, Video, channel_key};
use crate::options::Options;
use crate::screens::channel::Channel;
use crate::screens::home::Home;
use crate::screens::library::LibraryScreen;
use crate::screens::playlist::PlaylistScreen;
use crate::screens::search::Search;
use crate::screens::subscriptions::Subscriptions;
use crate::screens::watch::Watch;
use crate::source::Source;

/// The width of the shell's side menu.
/// The icon rail's width; it opens over the page when the pointer is on it.
pub const SIDEBAR: f32 = 64.0;
/// The menu's width when it is pinned open.
const SIDEBAR_WIDE: f32 = 244.0;

static PINNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How much width the menu takes from the page.
pub fn rail_width() -> f32 {
    if PINNED.load(std::sync::atomic::Ordering::Relaxed) {
        SIDEBAR_WIDE
    } else {
        SIDEBAR
    }
}
const SECTIONS: usize = 3;

/// Somewhere to go.
pub enum Route {
    Search(String),
    Watch(Box<Video>),
    Channel(Box<Person>),
    /// A playlist in the library or on a channel, by id.
    Playlist(String),
    /// A tab of the library.
    Library(usize),
    Section(usize),
}

/// What every screen is given.
#[derive(Clone)]
pub struct Ctx {
    pub app: WeakEntity<Reel>,
    pub source: Entity<Source>,
    pub library: Entity<Library>,
    pub pictures: Entity<Pictures>,
    pub options: Rc<Options>,
}

impl Ctx {
    /// Go there once the current click is done with.
    pub fn go(&self, route: Route, window: &mut Window, cx: &mut App) {
        let app = self.app.clone();
        window.defer(cx, move |window, cx| {
            app.update(cx, |app, cx| app.open(route, window, cx)).ok();
        });
    }
}

enum Screen {
    Home(Entity<Home>),
    Search(Entity<Search>),
    Watch(Entity<Watch>),
    Channel(Entity<Channel>),
    Subscriptions(Entity<Subscriptions>),
    Library(Entity<LibraryScreen>),
    Playlist(Entity<PlaylistScreen>),
}

impl Screen {
    fn element(&self) -> AnyElement {
        match self {
            Screen::Home(view) => view.clone().into_any_element(),
            Screen::Search(view) => view.clone().into_any_element(),
            Screen::Watch(view) => view.clone().into_any_element(),
            Screen::Channel(view) => view.clone().into_any_element(),
            Screen::Subscriptions(view) => view.clone().into_any_element(),
            Screen::Library(view) => view.clone().into_any_element(),
            Screen::Playlist(view) => view.clone().into_any_element(),
        }
    }

    /// The screen is on top again: read what did not arrive last time.
    fn enter(&self, cx: &mut App) {
        match self {
            Screen::Home(view) => view.update(cx, |screen, cx| screen.enter(cx)),
            Screen::Search(view) => view.update(cx, |screen, cx| screen.enter(cx)),
            Screen::Watch(view) => view.update(cx, |screen, cx| screen.enter(cx)),
            Screen::Channel(view) => view.update(cx, |screen, cx| screen.enter(cx)),
            Screen::Subscriptions(view) => view.update(cx, |screen, cx| screen.enter(cx)),
            Screen::Library(_) | Screen::Playlist(_) => {}
        }
    }

    /// The screen is about to be covered or dropped.
    fn leave(&self, cx: &mut App) {
        if let Screen::Watch(view) = self {
            view.update(cx, |screen, cx| screen.leave(cx));
        }
    }
}

pub struct Reel {
    ctx: Ctx,
    section: usize,
    stacks: [Vec<Screen>; SECTIONS],
    search: Entity<InputState>,
    palette: bool,
    commands: Vec<Command>,
    help: bool,
    /// The pointer is on the rail, so it shows names.
    rail_open: bool,
    /// The menu stays open and pushes the page.
    pinned: bool,
    you_open: bool,
    _tour: Option<gpui::Task<()>>,
    more_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl Reel {
    pub fn new(options: Options, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let source = cx.new(|_| Source::new(options.live, options.slow, options.mask, options.report));
        let library = cx.new(|_| Library::load(options.live, options.mask));
        let pictures = Pictures::new(cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search videos"));
        let ctx = Ctx {
            app: cx.entity().downgrade(),
            source,
            library,
            pictures,
            options: Rc::new(options),
        };
        let subscriptions = vec![
            cx.observe(&ctx.source, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &search,
                window,
                |this, search, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        let query = search.read(cx).value().trim().to_string();
                        if !query.is_empty() {
                            this.open(Route::Search(query), window, cx);
                        }
                    }
                    _ => cx.notify(),
                },
            ),
            {
                let app = cx.entity().downgrade();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let handled = app
                        .update(cx, |app, cx| app.key(&event.keystroke, window, cx))
                        .unwrap_or(false);
                    if handled {
                        cx.stop_propagation();
                    }
                })
            },
        ];
        let options_rail = ctx.options.rail;
        let options_pin = ctx.options.pin;
        PINNED.store(options_pin, std::sync::atomic::Ordering::Relaxed);
        let mut reel = Reel {
            ctx,
            section: 0,
            stacks: Default::default(),
            search,
            palette: false,
            commands: Vec::new(),
            help: false,
            rail_open: options_rail,
            pinned: options_pin,
            you_open: true,
            _tour: None,
            more_open: false,
            _subscriptions: subscriptions,
        };
        reel.ensure_root(cx);
        if reel.ctx.options.light {
            set_mode(Mode::Light, cx);
        }
        reel.open_from_options(window, cx);
        if reel.ctx.options.tour {
            reel._tour = Some(reel.tour(window, cx));
        }
        reel
    }

    /// `--tour`: a timed walk through the app, driven through the same calls a click makes.
    fn tour(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Task<()> {
        use std::time::Duration;
        enum Step {
            Rail(bool),
            Pin(bool),
            Route(fn() -> Route),
            Theme(Mode),
            Chip(usize),
            Key(&'static str),
            Palette,
            Help(bool),
            Preview(glint::components::loading::Preview),
        }
        use glint::components::loading::Preview;
        let steps: Vec<(f32, Step)> = if self.ctx.options.tour_long {
            vec![
                (4.5, Step::Chip(2)),
                (7.5, Step::Chip(5)),
                (10.5, Step::Rail(true)),
                (14.0, Step::Pin(true)),
                (16.5, Step::Pin(false)),
                (17.0, Step::Rail(false)),
                (18.0, Step::Route(|| Route::Search("bread".into()))),
                (21.5, Step::Route(|| Route::Watch(Box::new(data::video(3))))),
                (26.0, Step::Key("l")),
                (28.0, Step::Key("t")),
                (30.0, Step::Key("t")),
                (32.0, Step::Route(|| Route::Channel(Box::new(data::video(3).channel)))),
                (36.5, Step::Route(|| Route::Section(1))),
                (40.5, Step::Route(|| Route::Library(0))),
                (43.0, Step::Route(|| Route::Library(1))),
                (45.0, Step::Route(|| Route::Library(2))),
                (47.0, Step::Route(|| Route::Library(3))),
                (49.0, Step::Route(|| Route::Playlist("weekend".into()))),
                (52.0, Step::Palette),
                (54.5, Step::Help(true)),
                (57.5, Step::Help(false)),
                (58.0, Step::Preview(Preview::Loading)),
                (60.0, Step::Preview(Preview::Empty)),
                (62.0, Step::Preview(Preview::Error)),
                (64.0, Step::Preview(Preview::Normal)),
                (64.5, Step::Route(|| Route::Section(0))),
                (65.0, Step::Route(|| Route::Section(0))),
                (66.0, Step::Theme(Mode::Light)),
                (69.0, Step::Theme(Mode::Dark)),
            ]
        } else {
            vec![
                (4.5, Step::Rail(true)),
                (7.5, Step::Rail(false)),
                (8.0, Step::Route(|| Route::Watch(Box::new(data::video(3))))),
                (14.0, Step::Route(|| Route::Channel(Box::new(data::video(3).channel)))),
                (19.5, Step::Route(|| Route::Section(1))),
                (23.0, Step::Route(|| Route::Library(3))),
                (26.0, Step::Theme(Mode::Light)),
                (29.0, Step::Theme(Mode::Dark)),
                (30.0, Step::Route(|| Route::Section(0))),
                (30.4, Step::Route(|| Route::Section(0))),
            ]
        };
        cx.spawn_in(window, async move |this, cx| {
            let mut at = 0.0f32;
            for (when, step) in steps {
                cx.background_executor()
                    .timer(Duration::from_secs_f32((when - at).max(0.0)))
                    .await;
                at = when;
                let done = this.update_in(cx, |app, window, cx| match step {
                    Step::Rail(open) => {
                        app.rail_open = open;
                        cx.notify();
                    }
                    Step::Route(route) => app.open(route(), window, cx),
                    Step::Theme(mode) => set_mode(mode, cx),
                    Step::Pin(pin) => {
                        app.pinned = pin;
                        PINNED.store(pin, std::sync::atomic::Ordering::Relaxed);
                        cx.notify();
                    }
                    Step::Chip(n) => {
                        if let Some(Screen::Home(view)) = app.top() {
                            view.clone().update(cx, |home, cx| home.choose(n, cx));
                        }
                    }
                    Step::Key(key) => {
                        if let Some(Screen::Watch(view)) = app.top() {
                            view.clone().update(cx, |watch, cx| watch.key(key, false, window, cx));
                        }
                    }
                    Step::Palette => app.show_palette(cx),
                    Step::Help(on) => {
                        if on {
                            app.palette = false;
                            app.help = true;
                            app.covered(true, cx);
                            cx.notify();
                        } else {
                            app.hide_overlays(cx);
                        }
                    }
                    Step::Preview(state) => glint::components::loading::set_preview(state, cx),
                });
                if done.is_err() {
                    return;
                }
            }
        })
    }

    /// `--open`, for screenshots and for recording a screen directly.
    fn open_from_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.ctx.options.clone();
        let Some(screen) = options.open.as_deref() else {
            return;
        };
        let query = options.query.clone().unwrap_or_default();
        let sample = data::video(options.scroll);
        match screen {
            "home" => {}
            "watch" => {
                let video = match &options.id {
                    Some(id) => Video {
                        id: id.clone(),
                        ..Video::default()
                    },
                    None => data::video(options.category),
                };
                self.open(Route::Watch(Box::new(video)), window, cx)
            }
            "channel" => {
                let person = match &options.id {
                    Some(handle) => Person {
                        handle: handle.clone(),
                        name: handle.clone(),
                        ..Person::default()
                    },
                    None => sample.channel,
                };
                self.open(Route::Channel(Box::new(person)), window, cx)
            }
            "subscriptions" => self.open(Route::Section(1), window, cx),
            "library" => self.open(Route::Library(options.category), window, cx),
            "playlist" => self.open(Route::Playlist("weekend".into()), window, cx),
            "search" => self.open(Route::Search(query), window, cx),
            "palette" => {
                self.show_palette(cx);
                self.query_palette(&query, cx);
            }
            "shortcuts" => self.help = true,
            other => eprintln!("unknown screen: {other}"),
        }
    }

    fn make(&self, route: Route, window: &mut Window, cx: &mut Context<Self>) -> Option<Screen> {
        let ctx = self.ctx.clone();
        Some(match route {
            Route::Search(query) => Screen::Search(cx.new(|cx| Search::new(ctx, query, cx))),
            Route::Watch(video) => Screen::Watch(cx.new(|cx| Watch::new(ctx, *video, window, cx))),
            Route::Channel(person) => Screen::Channel(cx.new(|cx| Channel::new(ctx, *person, cx))),
            Route::Playlist(id) => Screen::Playlist(cx.new(|cx| PlaylistScreen::new(ctx, id, cx))),
            Route::Library(_) | Route::Section(_) => return None,
        })
    }

    fn root(&self, section: usize, cx: &mut Context<Self>) -> Screen {
        let ctx = self.ctx.clone();
        match section {
            0 => Screen::Home(cx.new(|cx| Home::new(ctx, cx))),
            1 => Screen::Subscriptions(cx.new(|cx| Subscriptions::new(ctx, cx))),
            _ => Screen::Library(cx.new(|cx| LibraryScreen::new(ctx, cx))),
        }
    }

    /// Sections are built when they are first shown.
    fn ensure_root(&mut self, cx: &mut Context<Self>) {
        if self.stacks[self.section].is_empty() {
            let root = self.root(self.section, cx);
            self.stacks[self.section].push(root);
        }
    }

    fn top(&self) -> Option<&Screen> {
        self.stacks[self.section].last()
    }

    pub fn open(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = false;
        self.help = false;
        window.blur(cx);
        match route {
            Route::Section(section) => self.select(section, cx),
            Route::Library(tab) => {
                self.select(2, cx);
                self.stacks[2].truncate(1);
                if let Some(Screen::Library(view)) = self.top() {
                    view.clone().update(cx, |screen, cx| screen.select(tab, cx));
                }
            }
            route => {
                if let Some(top) = self.top() {
                    top.leave(cx);
                }
                if let Some(screen) = self.make(route, window, cx) {
                    self.stacks[self.section].push(screen);
                }
            }
        }
        cx.notify();
    }

    /// Choosing the section you are in goes back to its first screen.
    fn select(&mut self, section: usize, cx: &mut Context<Self>) {
        if let Some(top) = self.top() {
            top.leave(cx);
        }
        if section == self.section {
            self.stacks[section].truncate(1);
        }
        self.section = section.min(SECTIONS - 1);
        self.ensure_root(cx);
        if let Some(top) = self.top() {
            top.enter(cx);
        }
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stacks[self.section].len() < 2 {
            return;
        }
        window.blur(cx);
        if let Some(screen) = self.stacks[self.section].pop() {
            screen.leave(cx);
        }
        if let Some(top) = self.top() {
            top.enter(cx);
        }
        cx.notify();
    }

    /// The watch screen must keep its web view from covering an overlay.
    fn covered(&self, covered: bool, cx: &mut Context<Self>) {
        if let Some(Screen::Watch(view)) = self.top() {
            view.update(cx, |screen, cx| screen.set_covered(covered, cx));
        }
    }

    fn show_palette(&mut self, cx: &mut Context<Self>) {
        self.palette = true;
        self.commands = self.commands_for("", cx);
        self.covered(true, cx);
        cx.notify();
    }

    fn query_palette(&mut self, query: &str, cx: &mut Context<Self>) {
        self.commands = self.commands_for(query, cx);
        cx.notify();
    }

    fn hide_overlays(&mut self, cx: &mut Context<Self>) {
        self.palette = false;
        self.help = false;
        self.covered(false, cx);
        cx.notify();
    }

    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let key = stroke.key.as_str();
        let modifiers = stroke.modifiers;
        if self.palette || self.help {
            // The overlay handles its own keys.
            if modifiers.control && key == "k" {
                self.hide_overlays(cx);
                return true;
            }
            return false;
        }
        if modifiers.control || modifiers.platform {
            return match key {
                "k" => {
                    self.show_palette(cx);
                    true
                }
                "1" | "2" | "3" => {
                    let section = key.parse::<usize>().unwrap_or(1) - 1;
                    window.blur(cx);
                    self.select(section, cx);
                    true
                }
                _ => false,
            };
        }
        let typing = window
            .context_stack()
            .iter()
            .any(|context| context.contains("Input"));
        if typing {
            if key == "escape" {
                window.blur(cx);
                cx.notify();
                return true;
            }
            return false;
        }
        if modifiers.alt {
            if key == "left" {
                self.back(window, cx);
                return true;
            }
            return false;
        }
        match key {
            "/" if !modifiers.shift => {
                self.search.update(cx, |search, cx| search.focus(window, cx));
                true
            }
            "?" | "/" => {
                self.help = true;
                self.covered(true, cx);
                cx.notify();
                true
            }
            "backspace" => {
                self.back(window, cx);
                true
            }
            _ => match self.top() {
                Some(Screen::Watch(view)) => {
                    // A focused control keeps Space and the arrows for itself.
                    if window.focused(cx).is_some()
                        && matches!(key, "space" | "left" | "right" | "up" | "down")
                    {
                        return false;
                    }
                    let shift = modifiers.shift;
                    view.clone()
                        .update(cx, |screen, cx| screen.key(key, shift, window, cx))
                }
                _ => false,
            },
        }
    }

    /// What the palette offers for `query`.
    fn commands_for(&self, query: &str, cx: &App) -> Vec<Command> {
        let mut commands = Vec::new();
        let text = query.trim();
        let low = text.to_lowercase();
        let ctx = &self.ctx;
        let go = |route: fn() -> Route| {
            let ctx = ctx.clone();
            move |window: &mut Window, cx: &mut App| ctx.go(route(), window, cx)
        };

        if !text.is_empty() {
            let (ctx, query) = (ctx.clone(), text.to_string());
            commands.push(
                Command::new(format!("Search for \u{201c}{text}\u{201d}"))
                    .group("Search")
                    .icon("search")
                    .on_run(move |window, cx| ctx.go(Route::Search(query.clone()), window, cx)),
            );
        }

        let live = ctx.options.live;
        let library = ctx.library.read(cx);
        let videos: Vec<Video> = if text.is_empty() {
            library
                .saved
                .history
                .iter()
                .take(4)
                .map(|w| w.video.clone())
                .collect()
        } else if live {
            let saved = library.saved.history.iter().map(|w| &w.video);
            saved
                .chain(&library.saved.later)
                .filter(|v| v.title.to_lowercase().contains(&low))
                .take(6)
                .cloned()
                .collect()
        } else {
            data::videos(&format!("search:{text}"), 0, 6).items
        };
        let group = if text.is_empty() {
            "Watched lately"
        } else {
            "Videos"
        };
        for video in videos {
            let ctx = ctx.clone();
            commands.push(
                Command::new(video.title.clone())
                    .group(group)
                    .icon("play")
                    .on_run(move |window, cx| ctx.go(Route::Watch(Box::new(video.clone())), window, cx)),
            );
        }

        if !text.is_empty() {
            let known: Vec<Person> = if live {
                library.saved.follows.clone()
            } else {
                data::channels().collect()
            };
            let mut seen = std::collections::HashSet::new();
            for person in known
                .into_iter()
                .filter(|p| p.name.to_lowercase().contains(&low) && seen.insert(channel_key(p).to_string()))
                .take(4)
            {
                let ctx = ctx.clone();
                commands.push(
                    Command::new(person.name.clone())
                        .group("Channels")
                        .icon("user-round")
                        .on_run(move |window, cx| {
                            ctx.go(Route::Channel(Box::new(person.clone())), window, cx)
                        }),
                );
            }
        }

        let places: [(&str, &str, &str, fn() -> Route); 6] = [
            ("Home", "house", "Ctrl+1", || Route::Section(0)),
            ("Subscriptions", "tv", "Ctrl+2", || Route::Section(1)),
            ("History", "history", "Ctrl+3", || Route::Library(0)),
            ("Watch later", "clock", "", || Route::Library(1)),
            ("Liked videos", "thumbs-up", "", || Route::Library(2)),
            ("Playlists", "list-video", "", || Route::Library(3)),
        ];
        let matches = |label: &str| low.is_empty() || label.to_lowercase().contains(&low);
        for (label, icon, keys, route) in places {
            if matches(label) {
                let mut command = Command::new(label).group("Go to").icon(icon).on_run(go(route));
                if !keys.is_empty() {
                    command = command.shortcut(keys);
                }
                commands.push(command);
            }
        }
        if matches("Switch light and dark") {
            let dark = cx.theme().is_dark();
            commands.push(
                Command::new("Switch light and dark")
                    .group("Actions")
                    .icon(if dark { "sun" } else { "moon" })
                    .keywords(["theme", "appearance"])
                    .on_run(move |_, cx| set_mode(if dark { Mode::Light } else { Mode::Dark }, cx)),
            );
        }
        if matches("Keyboard shortcuts") {
            let app = ctx.app.clone();
            commands.push(
                Command::new("Keyboard shortcuts")
                    .group("Actions")
                    .icon("keyboard")
                    .shortcut("?")
                    .on_run(move |window, cx| {
                        let app = app.clone();
                        window.defer(cx, move |_, cx| {
                            app.update(cx, |app, cx| {
                                app.help = true;
                                app.covered(true, cx);
                                cx.notify();
                            })
                            .ok();
                        });
                    }),
            );
        }
        commands
    }

    fn title_center(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let focused = self.search.read(cx).focus_handle(cx).is_focused(window);
        let empty = self.search.read(cx).value().is_empty();
        let app = cx.entity();
        let can_go_back = self.stacks[self.section].len() > 1;
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            // The bar drags the window; presses here must reach the controls.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                IconButton::new("pin", if self.pinned { "panel-left-close" } else { "panel-left-open" })
                    .size(Size::Sm)
                    .on_click({
                        let app = cx.entity();
                        move |_, cx| {
                            app.update(cx, |app, cx| {
                                app.pinned = !app.pinned;
                                PINNED.store(app.pinned, std::sync::atomic::Ordering::Relaxed);
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(
                IconButton::new("back", "arrow-left")
                    .size(Size::Sm)
                    .disabled(!can_go_back)
                    .on_click(move |window, cx| {
                        app.update(cx, |app, cx| app.back(window, cx));
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(36.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .pl(px(12.0))
                    .pr(px(6.0))
                    .rounded(px(17.0))
                    .bg(t.surface_sunken)
                    .border_1()
                    .border_color(if focused { t.accent.opacity(0.7) } else { t.border })
                    .child(Icon::new("search").size(13.0).color(t.fg_subtle))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.search).appearance(false).bordered(false).small()),
                    )
                    .when(empty && !focused, |d| d.child(Kbd::new("/").size(Size::Sm))),
            )
            .into_any_element()
    }

    /// The side menu. It is 64 wide in the layout and opens over the page when the pointer is on
    /// it. Icons and labels sit on fixed columns, so nothing slides when it opens.
    fn rail(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        const ROW: f32 = 40.0;
        let t = cx.theme().clone();
        let open = self.rail_open || self.pinned;
        let section = self.section;
        let app = cx.entity();
        let follows = self.ctx.library.read(cx).saved.follows.clone();
        let soft = t.soft(Tone::Accent);
        let hover = t.surface_raised;

        // One row: a 24 wide lead column, then the label, then whatever trails.
        let row = |id: SharedString, lead: AnyElement, label: &str, selected: bool, trail: Option<AnyElement>| {
            div()
                .id(id)
                .h(px(ROW))
                .w_full()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(16.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .cursor_pointer()
                .text_size(px(14.0))
                .when(selected, |d| d.bg(soft).text_color(t.accent))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                .child(
                    div()
                        .w(px(24.0))
                        .h(px(24.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(lead),
                )
                .when(open, |d| {
                    d.child(div().flex_1().min_w_0().truncate().child(label.to_string()))
                        .children(trail)
                })
        };
        let icon = |name: &'static str, color: Hsla| Icon::new(name).size(20.0).color(color).into_any_element();
        let ink = |selected: bool| if selected { t.accent } else { t.fg };
        let chevron = |name: &'static str| Icon::new(name).size(16.0).color(t.fg_muted).into_any_element();
        // A group's rows hang from a thin guide line under the group's icon.
        let guide = |rows: Vec<AnyElement>| {
            div()
                .ml(px(31.0))
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(t.border)
                .rounded_bl(px(12.0))
                .children(rows)
                .into_any_element()
        };

        let mut body: Vec<AnyElement> = Vec::new();
        body.push(
            row("nav-home".into(), icon("house", ink(section == 0)), "Home", section == 0, None)
                .on_click(cx.listener(|this, _, window, cx| {
                    window.blur(cx);
                    this.select(0, cx);
                }))
                .into_any_element(),
        );
        body.push(
            row("nav-subs".into(), icon("tv", ink(section == 1)), "Subscriptions", section == 1, None)
                .on_click(cx.listener(|this, _, window, cx| {
                    window.blur(cx);
                    this.select(1, cx);
                }))
                .into_any_element(),
        );
        let you_selected = section == 2;
        body.push(
            row(
                "nav-you".into(),
                icon("library", ink(you_selected)),
                "Library",
                you_selected && !(open && self.you_open),
                Some(chevron(if self.you_open { "chevron-up" } else { "chevron-down" })),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.rail_open {
                    this.you_open = !this.you_open;
                    cx.notify();
                } else {
                    window.blur(cx);
                    this.open(Route::Library(0), window, cx);
                }
            }))
            .into_any_element(),
        );
        if open && self.you_open {
            let items: [(&str, &'static str, usize); 4] = [
                ("History", "rotate-ccw", 0),
                ("Playlists", "list-video", 3),
                ("Watch later", "clock", 1),
                ("Liked videos", "thumbs-up", 2),
            ];
            let rows = items
                .into_iter()
                .map(|(label, name, tab)| {
                    row(format!("nav-you-{tab}").into(), icon(name, t.fg), label, false, None)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            window.blur(cx);
                            this.open(Route::Library(tab), window, cx);
                        }))
                        .into_any_element()
                })
                .collect();
            body.push(guide(rows));
        }

        if open && !follows.is_empty() {
            body.push(
                div().h(px(1.0)).mx(px(12.0)).my(px(8.0)).bg(t.border).into_any_element(),
            );
            body.push(
                div()
                    .h(px(ROW))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Channels")
                    .into_any_element(),
            );
            let shown = if self.more_open { follows.len() } else { follows.len().min(4) };
            let mut rows: Vec<AnyElement> = follows
                .iter()
                .take(shown)
                .enumerate()
                .map(|(n, person)| {
                    // Made-up "new video" dots on sample data.
                    let unread = channel_key(person).bytes().map(usize::from).sum::<usize>() % 3 != 1;
                    let target = person.clone();
                    let dot = unread.then(|| {
                        div().size(px(6.0)).rounded_full().bg(t.accent).into_any_element()
                    });
                    row(
                        format!("nav-channel-{n}").into(),
                        crate::widgets::avatar(person, 24.0),
                        &person.name,
                        false,
                        dot,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.blur(cx);
                        this.open(Route::Channel(Box::new(target.clone())), window, cx);
                    }))
                    .into_any_element()
                })
                .collect();
            if follows.len() > 4 {
                let more = self.more_open;
                rows.push(
                    row(
                        "nav-more".into(),
                        icon(if more { "chevron-up" } else { "chevron-down" }, t.fg),
                        if more { "Show fewer" } else { "Show more" },
                        false,
                        None,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more_open = !this.more_open;
                        cx.notify();
                    }))
                    .into_any_element(),
                );
            }
            body.push(guide(rows));
        }

        let panel = div()
            .id("rail-panel")
            .h_full()
            .w(px(if open { SIDEBAR_WIDE } else { SIDEBAR }))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(8.0))
            .bg(t.surface)
            .border_r_1()
            .border_color(t.border)
            .overflow_y_scroll()
            .when(open && !self.pinned, |d| d.shadow(t.shadow_lg()))
            .children(body);
        div()
            .relative()
            .h_full()
            .w(px(rail_width()))
            .child(deferred(
                div()
                    .id("rail-hover")
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .on_hover(move |hot, _, cx| {
                        let hot = *hot;
                        app.update(cx, |app, cx| {
                            if app.rail_open != hot {
                                app.rail_open = hot;
                                cx.notify();
                            }
                        });
                    })
                    .child(panel),
            ))
            .into_any_element()
    }

    fn help_dialog(&self, cx: &mut Context<Self>) -> Dialog {
        let t = cx.theme().clone();
        let app = cx.entity();
        let groups: [(&str, &[(&[&str], &str)]); 2] = [
            (
                "Everywhere",
                &[
                    (&["Ctrl", "K"], "Search and jump to anything"),
                    (&["/"], "Search box"),
                    (&["Alt", "\u{2190}"], "Back"),
                    (&["Ctrl", "1\u{2013}3"], "Home, Subscriptions, Library"),
                    (&["?"], "This list"),
                ],
            ),
            (
                "Watching",
                &[
                    (&["K"], "Play or pause"),
                    (&["J"], "Back 10 seconds"),
                    (&["L"], "Forward 10 seconds"),
                    (&["\u{2191}", "\u{2193}"], "Volume"),
                    (&["M"], "Mute"),
                    (&["T"], "Theatre view"),
                    (&["Shift", "N"], "Next video"),
                ],
            ),
        ];
        let columns = div()
            .flex()
            .gap(px(28.0))
            .children(groups.into_iter().map(|(title, rows)| {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(px(9.0))
                    .child(div().text_size(px(12.0)).text_color(t.fg_subtle).child(title))
                    .children(rows.iter().map(|(keys, what)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .text_size(px(12.5))
                            .child(*what)
                            .child(Kbd::combo(keys.iter().copied()).size(Size::Sm))
                    }))
            }));
        Dialog::new("shortcuts")
            .open(self.help)
            .title("Keyboard shortcuts")
            .width(660.0)
            .on_close(move |_, cx| app.update(cx, |app, cx| app.hide_overlays(cx)))
            .child(columns)
    }
}

impl Render for Reel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = cx.entity();
        let status = self.ctx.source.read(cx).status();
        // The title bar's state preview forces every screen into one state.
        let body = self.top().map(Screen::element).map(|screen| {
            glint::components::loading::screen(
                cx,
                move || screen,
                || {
                    div()
                        .px(px(crate::widgets::PAD))
                        .pt(px(16.0))
                        .child(crate::widgets::grid_skeleton(3, 320.0, 3))
                        .into_any_element()
                },
            )
        });
        let rail = self.rail(window, cx);
        let shell = Shell::new("Reel", "play")
            .header(Header {
                height: 64.0,
                pad: crate::widgets::PAD,
                gap: 12.0,
                search_width: 720.0,
            })
            .status(status)
            .search(self.title_center(window, cx))
            .nav(rail)
            .selected(self.section)
            .preview()
            .transition(PageTransition::Fade, 260)
            .children(body);
        let palette = CommandPalette::new("palette")
            .open(self.palette)
            .placeholder("Search videos, channels and actions")
            .filter(false)
            .commands(if self.palette {
                self.commands.clone()
            } else {
                Vec::new()
            })
            .on_query({
                let app = app.clone();
                move |query, _, cx| {
                    let query = query.clone();
                    app.update(cx, |app, cx| app.query_palette(&query, cx));
                }
            })
            .on_close({
                let app = app.clone();
                move |_, cx| app.update(cx, |app, cx| app.hide_overlays(cx))
            });
        div()
            .size_full()
            .child(shell)
            .child(palette)
            .child(self.help_dialog(cx))
            .child(ToastStack::new("toasts"))
    }
}
