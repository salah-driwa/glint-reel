//! The watch screen: the player, what the video is, its comments and what to watch next. Beside
//! each other when there is room, one under the other when there is not.

use std::collections::HashSet;
use std::ops::Range;

use glint::components::button::{Button, ButtonVariant, Size};
use glint::components::loading::{Load, nothing};
use glint::components::overlays::{DropdownMenu, MenuItem, Toast, toast};
use glint::prelude::*;
use gpui::{
    ClipboardItem, HighlightStyle, InteractiveText, ListAlignment, ListOffset, ListState, Render, StyledText,
    Task,
};

use crate::app::{Ctx, Route};
use crate::embed::{Embed, Shown};
use crate::feed::scroller;
use crate::images::cached;
use crate::model::{Comment, Details, Person, Thread, Token, Video, dotted, seconds, short};
use crate::player::{Player, PlayerEvent};
use crate::screens::{content_width, failed};
use crate::source::receive;
use crate::widgets::{self, PAD, avatar, channel_link, chip};

/// Narrower than this, up next goes under the description.
const NARROW: f32 = 880.0;
const NEXT_BELOW: usize = 6;

/// One item of the main list.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Player,
    Heading,
    Description,
    NextTitle,
    Next(usize),
    CommentsHead,
    Comment(usize),
    CommentsEnd,
}

pub struct Watch {
    ctx: Ctx,
    state: Load<()>,
    details: Details,
    player: Entity<Player>,
    embed: Option<Entity<Embed>>,
    threads: Vec<Thread>,
    threads_state: Load<()>,
    threads_next: Option<Token>,
    threads_loading: bool,
    newest: bool,
    open_replies: HashSet<String>,
    liked_comments: HashSet<String>,
    expanded: bool,
    up_next: Vec<Video>,
    next_token: Option<Token>,
    next_loading: bool,
    theatre: bool,
    side_by_side: bool,
    /// Space left of the text in the main column, and its width.
    inset: f32,
    column: f32,
    player_width: f32,
    main: ListState,
    side: ListState,
    plan: Vec<Block>,
    /// Blocks to skip once the page is there (`--scroll`).
    skip: usize,
    details_task: Option<Task<()>>,
    threads_task: Option<Task<()>>,
    next_task: Option<Task<()>>,
}

/// The times written in `text`, and where they are.
fn timestamps(text: &str) -> Vec<(Range<usize>, u32)> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_ascii_digit() || c == ':' {
            start.get_or_insert(at);
        } else if let Some(from) = start.take()
            && let Some(time) = seconds(&text[from..at])
        {
            found.push((from..at, time));
        }
    }
    found
}

impl Watch {
    pub fn new(ctx: Ctx, video: Video, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = ctx.options.clone();
        let live = ctx.source.read(cx).is_live();
        let shown = if options.embed_test {
            Some(Shown::Test)
        } else if options.embed && live {
            Some(Shown::Watch(video.id.clone()))
        } else {
            None
        };
        let embed = shown.map(|shown| cx.new(|_| Embed::new(shown, options.report)));
        let player = cx.new(|cx| Player::new(ctx.clone(), video.clone(), embed.clone(), cx));
        cx.subscribe_in(
            &player,
            window,
            |watch, _, event: &PlayerEvent, window, cx| match event {
                PlayerEvent::Theatre => watch.theatre(cx),
                PlayerEvent::Next => watch.next(window, cx),
            },
        )
        .detach();
        cx.observe(&ctx.library, |_, _, cx| cx.notify()).detach();
        let progress = ctx.library.read(cx).progress(&video.id);
        ctx.library
            .update(cx, |library, cx| library.watched(&video, progress, cx));
        let skip = if options.open.as_deref() == Some("watch") {
            options.scroll
        } else {
            0
        };
        let mut watch = Watch {
            ctx,
            state: Load::Loading,
            details: Details {
                video,
                ..Details::default()
            },
            player,
            embed,
            threads: Vec::new(),
            threads_state: Load::Loading,
            threads_next: None,
            threads_loading: false,
            newest: false,
            open_replies: HashSet::new(),
            liked_comments: HashSet::new(),
            expanded: false,
            up_next: Vec::new(),
            next_token: None,
            next_loading: false,
            theatre: false,
            side_by_side: true,
            inset: PAD,
            column: 640.0,
            player_width: 640.0,
            main: ListState::new(0, ListAlignment::Top, px(400.0)),
            side: ListState::new(1, ListAlignment::Top, px(300.0)),
            plan: Vec::new(),
            skip,
            details_task: None,
            threads_task: None,
            next_task: None,
        };
        watch.replan();
        watch.load(cx);
        watch
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.state = Load::Loading;
        self.threads_state = Load::Loading;
        let video = self.details.video.clone();
        let answer = self
            .ctx
            .source
            .update(cx, |source, cx| source.details(&video, cx));
        self.details_task = receive(self, answer, cx, Watch::arrived);
        cx.notify();
    }

    fn arrived(&mut self, result: Result<Details, SharedString>, cx: &mut Context<Self>) {
        match result {
            Ok(mut details) => {
                let next = std::mem::take(&mut details.up_next);
                self.up_next = next.items;
                self.next_token = next.next;
                self.details = details;
                self.state = Load::Ready(());
                self.side.reset(self.up_next.len() + 1);
                let video = self.details.video.clone();
                self.player.update(cx, |player, cx| player.describe(&video, cx));
                let progress = self.ctx.library.read(cx).progress(&video.id);
                self.ctx
                    .library
                    .update(cx, |library, cx| library.watched(&video, progress, cx));
                match self.details.comments.clone() {
                    Some(token) => self.load_comments(token, cx),
                    None => self.threads_state = Load::Ready(()),
                }
            }
            Err(why) => {
                self.state = Load::Failed(why);
                self.threads_state = Load::Ready(());
            }
        }
        self.replan();
        // Every block below the player is new.
        self.main.remeasure();
        if self.skip > 0 {
            self.main.scroll_to(ListOffset {
                item_ix: std::mem::take(&mut self.skip),
                offset_in_item: px(0.0),
            });
        }
    }

    fn load_comments(&mut self, token: Token, cx: &mut Context<Self>) {
        self.threads_loading = true;
        let newest = self.newest;
        let answer = self
            .ctx
            .source
            .update(cx, |source, cx| source.threads(&token, newest, cx));
        self.threads_task = receive(self, answer, cx, |watch, result, _| {
            watch.threads_loading = false;
            match result {
                Ok(batch) => {
                    watch.threads_next = batch.next.filter(|_| !batch.items.is_empty());
                    watch.threads.extend(batch.items);
                    watch.threads_state = Load::Ready(());
                }
                Err(why) if watch.threads.is_empty() => watch.threads_state = Load::Failed(why),
                Err(_) => watch.threads_next = None,
            }
            watch.replan();
            watch.end_changed();
        });
        cx.notify();
    }

    fn sort_comments(&mut self, newest: bool, cx: &mut Context<Self>) {
        if newest == self.newest {
            return;
        }
        self.newest = newest;
        self.threads.clear();
        self.threads_next = None;
        self.threads_state = Load::Loading;
        self.replan();
        if let Some(token) = self.details.comments.clone() {
            self.load_comments(token, cx);
        }
    }

    fn load_next(&mut self, token: Token, cx: &mut Context<Self>) {
        let answer = self.ctx.source.update(cx, |source, cx| source.more(&token, cx));
        self.next_task = receive(self, answer, cx, |watch, result, _| {
            watch.next_loading = false;
            let old = watch.up_next.len();
            match result {
                Ok(batch) => {
                    let known: HashSet<String> = watch.up_next.iter().map(|v| v.id.clone()).collect();
                    let fresh: Vec<Video> = batch
                        .items
                        .into_iter()
                        .filter(|v| !known.contains(&v.id) && v.id != watch.details.video.id)
                        .collect();
                    watch.next_token = batch.next.filter(|_| !fresh.is_empty());
                    watch.up_next.extend(fresh);
                }
                Err(_) => watch.next_token = None,
            }
            watch.side.splice(old..old + 1, watch.up_next.len() - old + 1);
            watch.replan();
        });
        cx.notify();
    }

    /// The blocks the main list should have now.
    fn blocks(&self) -> Vec<Block> {
        let mut blocks = Vec::new();
        if self.embed.is_none() {
            blocks.push(Block::Player);
        }
        blocks.push(Block::Heading);
        blocks.push(Block::Description);
        if !self.side_by_side && !self.up_next.is_empty() {
            blocks.push(Block::NextTitle);
            blocks.extend((0..self.up_next.len().min(NEXT_BELOW)).map(Block::Next));
        }
        if matches!(self.state, Load::Ready(())) {
            blocks.push(Block::CommentsHead);
        }
        blocks.extend((0..self.threads.len()).map(Block::Comment));
        blocks.push(Block::CommentsEnd);
        blocks
    }

    /// Change only the part of the list that differs, so the scroll position holds.
    fn replan(&mut self) {
        let new = self.blocks();
        let front = self.plan.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let back = self.plan[front..]
            .iter()
            .rev()
            .zip(new[front..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let old = front..self.plan.len() - back;
        let count = new.len() - back - front;
        if !old.is_empty() || count > 0 {
            self.main.splice(old, count);
        }
        self.plan = new;
    }

    fn remeasure(&mut self, block: Block) {
        if let Some(at) = self.plan.iter().position(|b| *b == block) {
            self.main.remeasure_items(at..at + 1);
        }
    }

    fn end_changed(&mut self) {
        self.remeasure(Block::CommentsEnd);
    }

    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if let Some(embed) = &self.embed {
            embed.update(cx, |embed, _| embed.set_away(false));
        }
        if matches!(self.state, Load::Failed(_)) {
            self.load(cx);
        } else if matches!(self.threads_state, Load::Failed(_) | Load::Loading)
            && let Some(token) = self.details.comments.clone()
        {
            self.threads_state = Load::Loading;
            self.load_comments(token, cx);
        }
        cx.notify();
    }

    /// Keep the place in the video, and stop it.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        let progress = self.player.read(cx).progress();
        let video = self.details.video.clone();
        self.ctx
            .library
            .update(cx, |library, cx| library.watched(&video, progress, cx));
        self.player.update(cx, |player, cx| player.pause(cx));
        self.ctx.source.update(cx, |source, cx| source.stop_playing(cx));
        if let Some(embed) = &self.embed {
            embed.update(cx, |embed, _| embed.set_away(true));
        }
    }

    pub fn set_covered(&mut self, covered: bool, cx: &mut Context<Self>) {
        if let Some(embed) = &self.embed {
            embed.update(cx, |embed, _| embed.set_covered(covered));
        }
    }

    fn theatre(&mut self, cx: &mut Context<Self>) {
        self.theatre = !self.theatre;
        cx.notify();
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(video) = self.up_next.first() {
            self.ctx.go(Route::Watch(Box::new(video.clone())), window, cx);
        }
    }

    pub fn key(&mut self, key: &str, shift: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let player = self.player.clone();
        match key {
            "k" | "space" => player.update(cx, |player, cx| player.toggle(cx)),
            "j" => player.update(cx, |player, cx| player.skip(-10.0, cx)),
            "l" => player.update(cx, |player, cx| player.skip(10.0, cx)),
            "left" => player.update(cx, |player, cx| player.skip(-5.0, cx)),
            "right" => player.update(cx, |player, cx| player.skip(5.0, cx)),
            "up" => player.update(cx, |player, cx| player.turn(5.0, cx)),
            "down" => player.update(cx, |player, cx| player.turn(-5.0, cx)),
            "m" => player.update(cx, |player, cx| player.mute(cx)),
            "t" => self.theatre(cx),
            "n" if shift => self.next(window, cx),
            _ => return false,
        }
        true
    }

    /// Fit the columns and the player into the window.
    fn fit(&mut self, window: &Window, cx: &mut Context<Self>) -> f32 {
        let width = content_width(window);
        let height = f32::from(window.viewport_size().height);
        let side_by_side = width >= NARROW && !self.theatre;
        let side = match side_by_side {
            false => 0.0,
            true if width >= 1000.0 => 372.0,
            true => 320.0,
        };
        let main = width - side;
        let (inset, column) = if side_by_side {
            (PAD, main - PAD - 12.0)
        } else {
            let column = (main - PAD * 2.0).min(1180.0);
            (((main - column) / 2.0).floor(), column)
        };
        // Room stays under the player for the title.
        let tallest = (height - 210.0).max(220.0);
        let player_width = column.min(tallest * 16.0 / 9.0).floor();
        if side_by_side != self.side_by_side {
            self.side_by_side = side_by_side;
            self.replan();
        }
        if (inset, column, player_width) != (self.inset, self.column, self.player_width) {
            self.inset = inset;
            self.column = column;
            self.player_width = player_width;
            // Heights follow widths; the list only notices its own.
            self.main.remeasure();
        }
        self.player.update(cx, |player, _| player.set_width(player_width));
        side
    }

    /// A block in the main column.
    fn padded(&self, child: impl IntoElement) -> gpui::Div {
        div()
            .w_full()
            .pl(px(self.inset))
            .child(div().w(px(self.column)).child(child))
    }

    fn player_box(&self) -> AnyElement {
        self.padded(
            div()
                .flex()
                .when(!self.side_by_side, |d| d.justify_center())
                .child(self.player.clone()),
        )
        .pt(px(4.0))
        .pb(px(12.0))
        .into_any_element()
    }

    fn subscribe(&self, person: &Person, cx: &mut Context<Self>) -> AnyElement {
        let following = self.ctx.library.read(cx).follows(person);
        let library = self.ctx.library.clone();
        let person = person.clone();
        Button::new("subscribe")
            .label(if following { "Subscribed" } else { "Subscribe" })
            .when_some(following.then_some("bell"), Button::icon)
            .variant(if following {
                ButtonVariant::Soft
            } else {
                ButtonVariant::Primary
            })
            .size(Size::Sm)
            .pill()
            .on_click(move |_, window, cx| {
                let now = library.update(cx, |library, cx| library.toggle_follow(&person, cx));
                let text = if now {
                    "Subscribed on this PC"
                } else {
                    "Subscription removed"
                };
                toast(Toast::new(text).icon("bell"), window, cx);
            })
            .into_any_element()
    }

    fn actions(&self, cx: &mut Context<Self>) -> AnyElement {
        let video = self.details.video.clone();
        let library = self.ctx.library.read(cx);
        let liked = library.is_liked(&video.id);
        let disliked = library.is_disliked(&video.id);
        let later = library.is_later(&video.id);
        let playlists: Vec<(String, bool)> = library
            .saved
            .playlists
            .iter()
            .enumerate()
            .map(|(n, p)| (p.title.clone(), library.in_playlist(n, &video.id)))
            .collect();
        let saved = later || playlists.iter().any(|(_, inside)| *inside);

        // On is a tint of the accent, off is plain.
        let toggle = |id: &'static str, icon: &'static str, on: bool| {
            Button::new(id)
                .icon(icon)
                .variant(if on {
                    ButtonVariant::Soft
                } else {
                    ButtonVariant::Secondary
                })
                .tone(if on { Tone::Accent } else { Tone::Neutral })
                .size(Size::Sm)
                .pill()
        };
        let library = self.ctx.library.clone();
        let like = {
            let (library, video) = (library.clone(), video.clone());
            let button = toggle("like", "thumbs-up", liked)
                .tooltip("I like this")
                .on_click(move |_, _, cx| {
                    library.update(cx, |library, cx| library.toggle_like(&video, cx));
                });
            match self.details.likes.is_empty() {
                true => button,
                false => button.label(self.details.likes.clone()),
            }
        };
        let dislike = {
            let (library, video) = (library.clone(), video.clone());
            toggle("dislike", "thumbs-down", disliked)
                .tooltip("I dislike this")
                .on_click(move |_, _, cx| {
                    library.update(cx, |library, cx| library.toggle_dislike(&video, cx));
                })
        };
        let link = if video.url.is_empty() {
            format!("https://reel.invalid/watch/{}", video.id.replace(':', "-"))
        } else {
            video.url.clone()
        };
        let share = toggle("share", "share-2", false)
            .label("Share")
            .on_click(move |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                toast(Toast::new("Link copied").icon("link"), window, cx);
            });

        let mut items = vec![{
            let (library, video) = (library.clone(), video.clone());
            MenuItem::new("Watch later")
                .icon("clock")
                .selected(later)
                .on_select(move |_, cx| {
                    library.update(cx, |library, cx| library.toggle_later(&video, cx));
                })
        }];
        if !playlists.is_empty() {
            items.push(MenuItem::separator());
            items.push(MenuItem::header("Playlists"));
        }
        for (n, (title, inside)) in playlists.into_iter().enumerate() {
            let (library, video) = (library.clone(), video.clone());
            items.push(
                MenuItem::new(title)
                    .icon("list-video")
                    .selected(inside)
                    .on_select(move |_, cx| {
                        library.update(cx, |library, cx| library.toggle_in_playlist(n, &video, cx));
                    }),
            );
        }
        let save = DropdownMenu::new("save")
            .trigger(toggle("save-button", "bookmark", saved).label("Save"))
            .items(items);

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .child(like)
            .child(dislike)
            .child(share)
            .child(save)
            .into_any_element()
    }

    fn heading(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let video = &self.details.video;
        let channel = &video.channel;
        let waiting = matches!(self.state, Load::Loading);
        let face = {
            let (ctx, person) = (self.ctx.clone(), channel.clone());
            div()
                .id("watch-face")
                .flex_none()
                .cursor_pointer()
                .child(avatar(channel, 40.0))
                .on_click(move |_, window, cx| ctx.go(Route::Channel(Box::new(person.clone())), window, cx))
        };
        let title = if video.title.is_empty() && waiting {
            "Loading\u{2026}".to_string()
        } else {
            video.title.clone()
        };
        let column =
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(19.0))
                        .line_height(px(25.0))
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(div().flex().items_center().gap(px(10.0)).when(
                            !channel.name.is_empty(),
                            |d| {
                                d.child(face)
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .max_w(px(240.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .text_size(px(14.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(
                                                        channel_link(channel, "watch-channel", &self.ctx, cx)
                                                            .text_color(t.fg),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(t.fg_subtle)
                                                    .child(self.details.followers.clone()),
                                            ),
                                    )
                                    .child(div().pl(px(6.0)).child(self.subscribe(channel, cx)))
                            },
                        ))
                        .child(self.actions(cx)),
                );
        self.padded(column).pb(px(12.0)).into_any_element()
    }

    fn description(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let panel = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(t.surface_raised);
        let panel = match &self.state {
            Load::Loading => panel.child(widgets::bars("description", &[180.0, 420.0, 380.0])),
            Load::Failed(why) => {
                let watch = cx.entity();
                return self
                    .padded(failed(why.clone(), move |_, cx| {
                        watch.update(cx, |watch, cx| watch.load(cx))
                    }))
                    .into_any_element();
            }
            Load::Ready(()) => {
                let video = &self.details.video;
                let lines: Vec<&str> = video.description.lines().collect();
                let long = lines.len() > 3;
                let text = if self.expanded || !long {
                    video.description.clone()
                } else {
                    lines[..3].join("\n")
                };
                let stamps = timestamps(&text);
                let ranges: Vec<Range<usize>> = stamps.iter().map(|(range, _)| range.clone()).collect();
                let accent = HighlightStyle {
                    color: Some(t.accent),
                    ..HighlightStyle::default()
                };
                let styled = StyledText::new(text.clone())
                    .with_highlights(ranges.iter().map(|range| (range.clone(), accent)));
                let player = self.player.clone();
                let written =
                    InteractiveText::new("description-text", styled).on_click(ranges, move |n, _, cx| {
                        cx.stop_propagation();
                        if let Some((_, time)) = stamps.get(n) {
                            let time = *time as f32;
                            player.update(cx, |player, cx| player.seek(time, cx));
                        }
                    });
                let meta = dotted([video.views.as_str(), video.published.as_str()]);
                panel
                    .when(!meta.is_empty(), |d| {
                        d.child(div().font_weight(FontWeight::SEMIBOLD).child(meta))
                    })
                    .child(div().line_height(px(20.0)).child(written))
                    .when(long, |d| {
                        d.child(
                            div()
                                .id("description-more")
                                .flex()
                                .cursor_pointer()
                                .text_color(t.fg_muted)
                                .hover(|s| s.text_color(t.fg))
                                .child(if self.expanded { "Show less" } else { "Show more" })
                                .on_click(cx.listener(|watch, _, _, cx| {
                                    watch.expanded = !watch.expanded;
                                    watch.remeasure(Block::Description);
                                    cx.notify();
                                })),
                        )
                    })
            }
        };
        self.padded(panel).pb(px(16.0)).into_any_element()
    }

    fn comments_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = if self.details.comment_count.is_empty() {
            short(self.threads.len() as u64)
        } else {
            self.details.comment_count.clone()
        };
        let sorts = (!self.ctx.source.read(cx).is_live()).then(|| {
            div()
                .flex()
                .gap(px(6.0))
                .child(
                    chip("sort-top", "Top", !self.newest, cx)
                        .on_click(cx.listener(|watch, _, _, cx| watch.sort_comments(false, cx))),
                )
                .child(
                    chip("sort-newest", "Newest", self.newest, cx)
                        .on_click(cx.listener(|watch, _, _, cx| watch.sort_comments(true, cx))),
                )
        });
        self.padded(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{count} comments")),
                )
                .children(sorts),
        )
        .pb(px(8.0))
        .into_any_element()
    }

    fn written(&self, comment: &Comment, size: f32) -> gpui::Div {
        div().flex().gap(px(12.0)).child(avatar(&comment.author, size))
    }

    fn comment(&self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(thread) = self.threads.get(n) else {
            return div().into_any_element();
        };
        let t = cx.theme().clone();
        let comment = &thread.comment;
        let liked = self.liked_comments.contains(&comment.id);
        let open = self.open_replies.contains(&comment.id);
        let likes = comment.likes + u64::from(liked);
        let name = |comment: &Comment| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(comment.author.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.fg_subtle)
                        .child(comment.posted.clone()),
                )
        };
        let text = |comment: &Comment| div().line_height(px(19.0)).child(comment.text.clone());
        let id = comment.id.clone();
        let like = div()
            .id(("comment-like", n))
            .flex()
            .items_center()
            .gap(px(5.0))
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(12.0))
            .cursor_pointer()
            .text_size(px(11.5))
            .text_color(if liked { t.accent } else { t.fg_muted })
            .when(liked, |d| d.bg(t.soft(Tone::Accent)))
            .hover(|s| s.bg(t.soft(Tone::Accent)))
            .child(
                Icon::new("thumbs-up")
                    .size(13.0)
                    .color(if liked { t.accent } else { t.fg_muted }),
            )
            .when(likes > 0, |d| d.child(short(likes)))
            .on_click(cx.listener(move |watch, _, _, cx| {
                if !watch.liked_comments.remove(&id) {
                    watch.liked_comments.insert(id.clone());
                }
                cx.notify();
            }));

        let replies = (thread.reply_count > 0).then(|| {
            let words = match thread.reply_count {
                1 => "1 reply".to_string(),
                count => format!("{} replies", short(count)),
            };
            if thread.replies.is_empty() {
                // The live page gives only the number.
                return div()
                    .text_size(px(12.0))
                    .text_color(t.fg_subtle)
                    .child(words)
                    .into_any_element();
            }
            let id = comment.id.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div().flex().child(
                        div()
                            .id(("replies", n))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .h(px(26.0))
                            .px(px(8.0))
                            .ml(px(-8.0))
                            .rounded(px(13.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(t.accent)
                            .hover(|s| s.bg(t.soft(Tone::Accent)))
                            .child(
                                Icon::new(if open { "chevron-up" } else { "chevron-down" })
                                    .size(13.0)
                                    .color(t.accent),
                            )
                            .child(words)
                            .on_click(cx.listener(move |watch, _, _, cx| {
                                if !watch.open_replies.remove(&id) {
                                    watch.open_replies.insert(id.clone());
                                }
                                watch.remeasure(Block::Comment(n));
                                cx.notify();
                            })),
                    ),
                )
                .when(open, |d| {
                    d.children(thread.replies.iter().map(|reply| {
                        self.written(reply, 26.0).child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(3.0))
                                .child(name(reply))
                                .child(text(reply)),
                        )
                    }))
                })
                .into_any_element()
        });

        let row = self.written(comment, 36.0).child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.0))
                .when(thread.pinned, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(11.0))
                            .text_color(t.fg_subtle)
                            .child(Icon::new("pin").size(11.0).color(t.fg_subtle))
                            .child("Pinned"),
                    )
                })
                .child(name(comment))
                .child(text(comment))
                .child(div().flex().ml(px(-8.0)).child(like))
                .children(replies),
        );
        self.padded(row).py(px(8.0)).into_any_element()
    }

    fn comments_end(&self, cx: &mut Context<Self>) -> AnyElement {
        let inner = match (&self.state, &self.threads_state) {
            (Load::Failed(_), _) => div().into_any_element(),
            (Load::Loading, _) | (_, Load::Loading) => widgets::rows_skeleton_faces("comments", 3),
            _ if self.threads_loading => widgets::rows_skeleton_faces("comments", 2),
            (_, Load::Failed(why)) => {
                let watch = cx.entity();
                failed(why.clone(), move |_, cx| {
                    watch.update(cx, |watch, cx| {
                        if let Some(token) = watch.details.comments.clone() {
                            watch.threads_state = Load::Loading;
                            watch.load_comments(token, cx);
                        }
                    })
                })
            }
            _ if self.threads.is_empty() => nothing(
                "No comments",
                "Comments are turned off or nobody has written one yet.",
            ),
            _ if self.threads_next.is_none() => widgets::end_of_list("No more comments", cx),
            _ => div().h(px(PAD)).into_any_element(),
        };
        self.padded(inner).pt(px(4.0)).pb(px(PAD)).into_any_element()
    }

    fn next_title(&self) -> AnyElement {
        self.padded(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .child("Up next"),
        )
        .pb(px(6.0))
        .into_any_element()
    }

    fn block(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.plan.get(ix).copied() else {
            return div().into_any_element();
        };
        let near_end = match block {
            Block::Comment(n) => n + 5 >= self.threads.len(),
            Block::CommentsEnd => true,
            _ => false,
        };
        if near_end
            && !self.threads_loading
            && let Some(token) = self.threads_next.clone()
        {
            self.threads_loading = true;
            cx.defer_in(window, move |watch, _, cx| {
                watch.end_changed();
                watch.load_comments(token, cx);
            });
        }
        let element = match block {
            Block::Player => self.player_box(),
            Block::Heading => self.heading(cx),
            Block::Description => self.description(cx),
            Block::NextTitle => self.next_title(),
            Block::Next(n) => match self.up_next.get(n) {
                Some(video) => {
                    let row = widgets::compact(video, n, 180.0, &self.ctx, cx);
                    self.padded(row).pb(px(6.0)).into_any_element()
                }
                None => div().into_any_element(),
            },
            Block::CommentsHead => self.comments_head(cx),
            Block::Comment(n) => self.comment(n, cx),
            Block::CommentsEnd => self.comments_end(cx),
        };
        cached(&self.ctx.pictures, element)
    }

    fn side_item(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if ix + 4 >= self.up_next.len()
            && !self.next_loading
            && let Some(token) = self.next_token.clone()
        {
            self.next_loading = true;
            cx.defer_in(window, move |watch, _, cx| watch.load_next(token, cx));
        }
        let element = if let Some(video) = self.up_next.get(ix) {
            widgets::compact(video, ix, 160.0, &self.ctx, cx)
        } else if matches!(self.state, Load::Loading) || self.next_loading {
            widgets::rows_skeleton("next", if self.up_next.is_empty() { 7 } else { 2 }, 160.0)
        } else if matches!(self.state, Load::Failed(_)) {
            div().into_any_element()
        } else if self.up_next.is_empty() {
            nothing("Nothing queued", "There is nothing to suggest.")
        } else {
            widgets::end_of_list("That is all", cx)
        };
        let row = div().w_full().pr(px(12.0)).pb(px(6.0)).child(element);
        cached(&self.ctx.pictures, row)
    }
}

impl Render for Watch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let side = self.fit(window, cx);
        let fixed = self.embed.is_some().then(|| self.player_box());
        let main = scroller("watch-main", &self.main, cx.processor(Watch::block), cx);
        let right = self.side_by_side.then(|| {
            div()
                .w(px(side))
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .pt(px(4.0))
                .child(scroller(
                    "watch-side",
                    &self.side,
                    cx.processor(Watch::side_item),
                    cx,
                ))
        });
        div()
            .size_full()
            .flex()
            .pt(px(widgets::TOP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .children(fixed)
                    .child(main),
            )
            .children(right)
    }
}
