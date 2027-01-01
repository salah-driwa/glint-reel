//! A channel: banner and identity over its videos, playlists and description.

use std::cmp::Reverse;

use glint::components::button::{Button, ButtonVariant, Size};
use glint::components::feedback::Skeleton;
use glint::components::loading::{Load, nothing};
use glint::components::navigation::{Tabs, TabsVariant};
use glint::components::overlays::{Toast, toast};
use glint::prelude::*;
use glint::scroll::ScrollView;
use gpui::{ListOffset, Render, Task};

use crate::app::Ctx;
use crate::feed::{Grid, Item, scroller};
use crate::images::cached;
use crate::model::{Batch, Person, Profile, Token, Video, age, amount, dotted};
use crate::screens::{content_width, failed};
use crate::source::receive;
use crate::widgets::{self, GAP, PAD, TOP, avatar, chip, picture};

const SORTS: [&str; 3] = ["Latest", "Popular", "Oldest"];

pub struct Channel {
    ctx: Ctx,
    state: Load<()>,
    profile: Profile,
    /// The videos in the order the page gave them; the grid holds them sorted.
    videos: Vec<Video>,
    tab: usize,
    sort: usize,
    grid: Grid,
    width: f32,
    skip: usize,
    task: Option<Task<()>>,
    more: Option<Task<()>>,
}

impl Channel {
    pub fn new(ctx: Ctx, person: Person, cx: &mut Context<Self>) -> Self {
        cx.observe(&ctx.library, |_, _, cx| cx.notify()).detach();
        let options = &ctx.options;
        let (tab, skip) = if options.open.as_deref() == Some("channel") {
            (options.category.min(2), options.scroll)
        } else {
            (0, 0)
        };
        let mut channel = Channel {
            ctx,
            state: Load::Loading,
            profile: Profile {
                person,
                ..Profile::default()
            },
            videos: Vec::new(),
            tab,
            sort: 0,
            grid: Grid::new(2),
            width: 900.0,
            skip,
            task: None,
            more: None,
        };
        channel.load(cx);
        channel
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.state = Load::Loading;
        self.grid.clear();
        let person = self.profile.person.clone();
        let answer = self
            .ctx
            .source
            .update(cx, |source, cx| source.profile(&person, cx));
        self.task = receive(self, answer, cx, |channel, result, _| match result {
            Ok(mut profile) => {
                let batch = std::mem::take(&mut profile.videos);
                channel.videos = batch.items.clone();
                channel.profile = profile;
                channel.grid.set(batch);
                channel.state = Load::Ready(());
                if channel.skip > 0 {
                    channel.grid.list.scroll_to(ListOffset {
                        item_ix: std::mem::take(&mut channel.skip),
                        offset_in_item: px(0.0),
                    });
                }
            }
            Err(why) => channel.state = Load::Failed(why),
        });
        cx.notify();
    }

    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, Load::Failed(_) | Load::Loading) && self.task.is_some() {
            self.load(cx);
        }
    }

    fn sort(&mut self, sort: usize, cx: &mut Context<Self>) {
        self.sort = sort;
        let mut items = self.videos.clone();
        match sort {
            1 => items.sort_by_key(|v| Reverse(amount(&v.views))),
            2 => items.sort_by_key(|v| Reverse(age(&v.published))),
            _ => {}
        }
        self.grid.replace(Batch { items, next: None });
        cx.notify();
    }

    fn load_more(&mut self, token: Token, cx: &mut Context<Self>) {
        self.grid.footer_changed();
        let answer = self.ctx.source.update(cx, |source, cx| source.more(&token, cx));
        self.more = receive(self, answer, cx, |channel, result, _| match result {
            Ok(mut batch) => {
                for video in &mut batch.items {
                    video.channel = channel.profile.person.clone();
                }
                channel.videos.extend(batch.items.iter().cloned());
                channel.grid.append(batch);
            }
            Err(_) => channel.grid.failed_more(),
        });
    }

    fn identity(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let person = &self.profile.person;
        let banner_width = self.width - PAD * 2.0;
        let banner_height = (banner_width * 0.17).round().clamp(110.0, 210.0);
        let waiting = matches!(self.state, Load::Loading);
        let numbers = dotted([
            if person.handle.starts_with('@') {
                person.handle.as_str()
            } else {
                ""
            },
            self.profile.followers.as_str(),
            self.profile.video_count.as_str(),
        ]);
        let banner = if waiting {
            Skeleton::new("channel-banner")
                .width(banner_width)
                .height(banner_height)
                .radius(16.0)
                .into_any_element()
        } else if self.profile.banner.is_empty() {
            div().into_any_element()
        } else {
            picture(&self.profile.banner, banner_width, banner_height, 16.0, cx).into_any_element()
        };
        let following = self.ctx.library.read(cx).follows(person);
        let follow = {
            let (library, person) = (self.ctx.library.clone(), person.clone());
            Button::new("channel-subscribe")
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
        };
        let details = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(5.0))
            .child(
                div()
                    .text_size(px(24.0))
                    .line_height(px(30.0))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(person.name.clone()),
            )
            .child(if waiting {
                widgets::bars("channel-numbers", &[240.0, 320.0])
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(div().text_color(t.fg_muted).child(numbers))
                    .child(
                        div()
                            .text_color(t.fg_subtle)
                            .line_clamp(2)
                            .child(person.about.clone()),
                    )
                    .into_any_element()
            })
            .child(div().flex().pt(px(4.0)).child(follow));
        div()
            .w_full()
            .px(px(PAD))
            .pt(px(TOP))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(banner)
            .child(
                div()
                    .flex()
                    .gap(px(18.0))
                    .child(avatar(person, 96.0))
                    .child(details),
            )
            .into_any_element()
    }

    fn tabs(&self, cx: &mut Context<Self>) -> AnyElement {
        let channel = cx.entity();
        let sorts = (self.tab == 0 && !self.ctx.source.read(cx).is_live()).then(|| {
            div()
                .flex()
                .gap(px(6.0))
                .children(SORTS.iter().enumerate().map(|(n, name)| {
                    chip(("sort", n), *name, n == self.sort, cx)
                        .on_click(cx.listener(move |channel, _, _, cx| channel.sort(n, cx)))
                }))
        });
        div()
            .w_full()
            .px(px(PAD))
            .py(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                Tabs::new("channel-tabs")
                    .tab("Videos")
                    .tab("Playlists")
                    .tab("About")
                    .variant(TabsVariant::Pill)
                    .selected(self.tab)
                    .on_change(move |tab, _, cx| {
                        let tab = *tab;
                        channel.update(cx, |channel, cx| {
                            channel.tab = tab;
                            cx.notify();
                        })
                    }),
            )
            .children(sorts)
            .into_any_element()
    }

    fn playlists(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.profile.playlists.is_empty() {
            return nothing("No playlists", "This channel has none to show.");
        }
        let width = self.grid.card_width();
        div()
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .px(px(PAD))
            .children(
                self.profile
                    .playlists
                    .iter()
                    .enumerate()
                    .map(|(n, playlist)| widgets::playlist_card(playlist, n, width, &self.ctx, cx)),
            )
            .into_any_element()
    }

    fn about(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let person = &self.profile.person;
        let mut lines = vec![
            ("info", person.about.clone()),
            ("users", self.profile.followers.clone()),
            ("video", self.profile.video_count.clone()),
        ];
        if !self.ctx.source.read(cx).is_live() {
            lines.push(("sparkles", "A made-up channel in Reel's sample data.".into()));
        }
        div()
            .px(px(PAD))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .children(
                lines
                    .into_iter()
                    .filter(|(_, text)| !text.is_empty())
                    .map(|(icon, text)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(Icon::new(icon).size(15.0).color(t.fg_subtle))
                            .child(text)
                    }),
            )
            .into_any_element()
    }

    fn item(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(token) = self.grid.wants_more(ix) {
            cx.defer_in(window, move |channel, _, cx| channel.load_more(token, cx));
        }
        let element = match self.grid.item(ix) {
            Item::Header(0) => self.identity(cx),
            Item::Header(_) => self.tabs(cx),
            Item::Row(range) => self.grid.row(range, &self.ctx, cx),
            Item::Footer => match &self.state {
                Load::Loading => div()
                    .px(px(PAD))
                    .child(widgets::grid_skeleton(
                        self.grid.columns(),
                        self.grid.card_width(),
                        2,
                    ))
                    .into_any_element(),
                Load::Failed(why) => {
                    let channel = cx.entity();
                    failed(why.clone(), move |_, cx| {
                        channel.update(cx, |channel, cx| channel.load(cx))
                    })
                }
                Load::Ready(()) if self.grid.is_empty() => {
                    nothing("No videos", "This channel has not posted any.")
                }
                Load::Ready(()) => self.grid.footer(cx),
            },
        };
        cached(&self.ctx.pictures, element)
    }
}

impl Render for Channel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = content_width(window);
        self.grid.layout(width);
        if width != self.width {
            self.width = width;
        }
        let body = if self.tab == 0 || !matches!(self.state, Load::Ready(())) {
            scroller("channel-scroll", &self.grid.list, cx.processor(Channel::item), cx)
        } else {
            let header = [self.identity(cx), self.tabs(cx)];
            let below = if self.tab == 1 {
                self.playlists(cx)
            } else {
                self.about(cx)
            };
            let content = div().flex().flex_col().pb(px(PAD)).children(header).child(below);
            ScrollView::new("channel-page")
                .child(cached(&self.ctx.pictures, content))
                .into_any_element()
        };
        div().size_full().flex().flex_col().child(body)
    }
}
