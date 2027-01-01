//! The channels followed on this PC, and their latest videos together.

use glint::components::loading::{Load, nothing};
use glint::prelude::*;
use gpui::{Render, ScrollHandle, Task};

use crate::app::{Ctx, Route};
use crate::feed::{Grid, Item, scroller};
use crate::images::cached;
use crate::model::{Batch, Person, Video, age, channel_key};
use crate::screens::{content_width, failed};
use crate::source::Answer;
use crate::widgets::{self, PAD, TOP, avatar};

/// Live pages are read one at a time, so only this many channels are read.
const LIVE_CHANNELS: usize = 6;
const PER_CHANNEL: usize = 6;

pub struct Subscriptions {
    ctx: Ctx,
    grid: Grid,
    state: Load<()>,
    /// The channels the feed was made for.
    loaded: Vec<String>,
    strip: ScrollHandle,
    task: Option<Task<()>>,
}

impl Subscriptions {
    pub fn new(ctx: Ctx, cx: &mut Context<Self>) -> Self {
        cx.observe(&ctx.library, |_, _, cx| cx.notify()).detach();
        let mut screen = Subscriptions {
            ctx,
            grid: Grid::new(1),
            state: Load::Loading,
            loaded: Vec::new(),
            strip: ScrollHandle::new(),
            task: None,
        };
        screen.load(cx);
        screen
    }

    fn follows(&self, cx: &App) -> Vec<Person> {
        self.ctx.library.read(cx).saved.follows.clone()
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let mut follows = self.follows(cx);
        self.loaded = follows.iter().map(|p| channel_key(p).to_string()).collect();
        self.grid.clear();
        if follows.is_empty() {
            self.task = None;
            self.state = Load::Ready(());
            cx.notify();
            return;
        }
        self.state = Load::Loading;
        if self.ctx.source.read(cx).is_live() {
            follows.truncate(LIVE_CHANNELS);
        }
        self.task = Some(cx.spawn(async move |this, cx| {
            let mut videos: Vec<Video> = Vec::new();
            let mut failures = Vec::new();
            for person in follows {
                let answer = this.update(cx, |screen, cx| {
                    screen
                        .ctx
                        .source
                        .update(cx, |source, cx| source.profile(&person, cx))
                });
                let Ok(answer) = answer else { return };
                let result = match answer {
                    Answer::Ready(profile) => Ok(profile),
                    Answer::Later(task) => task.await,
                };
                match result {
                    Ok(profile) => videos.extend(profile.videos.items.into_iter().take(PER_CHANNEL)),
                    Err(why) => failures.push(why),
                }
            }
            videos.sort_by_key(|v| age(&v.published));
            this.update(cx, |screen, cx| {
                screen.state = match failures.into_iter().next() {
                    Some(why) if videos.is_empty() => Load::Failed(why),
                    _ => Load::Ready(()),
                };
                screen.grid.set(Batch {
                    items: videos,
                    next: None,
                });
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Back on top: read again if the followed channels changed.
    pub fn enter(&mut self, cx: &mut Context<Self>) {
        let now: Vec<String> = self.follows(cx).iter().map(|p| channel_key(p).to_string()).collect();
        if now != self.loaded || matches!(self.state, Load::Failed(_)) {
            self.load(cx);
        }
    }

    fn strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let follows = self.follows(cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(PAD))
            .pt(px(TOP))
            .pb(px(10.0))
            .child(
                div()
                    .text_size(px(20.0))
                    .font_weight(FontWeight::BOLD)
                    .child("Subscriptions"),
            )
            .child(
                div()
                    .id("follow-strip")
                    .flex()
                    .gap(px(18.0))
                    .overflow_x_scroll()
                    .track_scroll(&self.strip)
                    .children(follows.into_iter().enumerate().map(|(n, person)| {
                        let (ctx, target) = (self.ctx.clone(), person.clone());
                        div()
                            .id(("follow", n))
                            .flex_none()
                            .w(px(84.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .child(avatar(&person, 56.0))
                            .child(
                                div()
                                    .w_full()
                                    .text_center()
                                    .text_size(px(12.0))
                                    .text_color(t.fg_muted)
                                    .truncate()
                                    .child(person.name.clone()),
                            )
                            .on_click(move |_, window, cx| {
                                ctx.go(Route::Channel(Box::new(target.clone())), window, cx)
                            })
                    })),
            )
            .into_any_element()
    }

    fn item(&mut self, ix: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let element = match self.grid.item(ix) {
            Item::Header(_) => self.strip(cx),
            Item::Row(range) => self.grid.row(range, &self.ctx, cx),
            Item::Footer => self.grid.footer(cx),
        };
        cached(&self.ctx.pictures, element)
    }
}

impl Render for Subscriptions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.grid.layout(content_width(window));
        if self.follows(cx).is_empty() {
            return div()
                .size_full()
                .p(px(PAD))
                .child(nothing(
                    "No subscriptions yet",
                    "Subscribe on a channel page and its videos gather here.",
                ))
                .into_any_element();
        }
        let body = match &self.state {
            Load::Loading => div()
                .px(px(PAD))
                .child(widgets::grid_skeleton(self.grid.columns(), self.grid.card_width(), 3))
                .into_any_element(),
            Load::Failed(why) => {
                let screen = cx.entity();
                failed(why.clone(), move |_, cx| {
                    screen.update(cx, |screen, cx| screen.load(cx))
                })
            }
            Load::Ready(()) if self.grid.is_empty() => div()
                .p(px(PAD))
                .child(nothing("No videos", "These channels have nothing to show."))
                .into_any_element(),
            Load::Ready(()) => scroller("subs-scroll", &self.grid.list, cx.processor(Subscriptions::item), cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(if matches!(self.state, Load::Ready(())) && !self.grid.is_empty() {
                div().into_any_element()
            } else {
                self.strip(cx)
            })
            .child(body)
            .into_any_element()
    }
}
