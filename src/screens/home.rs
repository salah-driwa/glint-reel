//! The first screen: category chips over a grid that goes on as you scroll.

use glint::components::loading::{Load, nothing};
use glint::prelude::*;
use gpui::{ListOffset, Render, ScrollHandle, Task};

use crate::app::Ctx;
use crate::data::CATEGORIES;
use crate::feed::{Grid, Item, scroller};
use crate::images::cached;
use crate::model::{Batch, Token, Video};
use crate::screens::{content_width, failed};
use crate::source::receive;
use crate::widgets::{self, PAD, TOP};

pub struct Home {
    ctx: Ctx,
    category: usize,
    grid: Grid,
    state: Load<()>,
    /// What is on screen is from last time, while the page is still being read.
    stale: bool,
    /// Rows to skip once the videos are there (`--scroll`).
    skip: usize,
    chips: ScrollHandle,
    task: Option<Task<()>>,
    more: Option<Task<()>>,
}

impl Home {
    pub fn new(ctx: Ctx, cx: &mut Context<Self>) -> Self {
        let options = &ctx.options;
        // `--category` and `--scroll` mean other things when another screen is opened.
        let here = matches!(options.open.as_deref(), None | Some("home"));
        let (category, skip) = if here {
            (options.category.min(CATEGORIES.len() - 1), options.scroll)
        } else {
            (0, 0)
        };
        let mut home = Home {
            ctx,
            category,
            grid: Grid::new(0),
            state: Load::Loading,
            stale: false,
            skip,
            chips: ScrollHandle::new(),
            task: None,
            more: None,
        };
        home.load(cx);
        home
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.more = None;
        let category = self.category;
        let saved = (category == 0)
            .then(|| self.ctx.source.read(cx).saved_home())
            .flatten();
        self.stale = saved.is_some();
        match saved {
            Some(items) => {
                self.grid.set(Batch { items, next: None });
                self.state = Load::Ready(());
            }
            None => {
                self.grid.clear();
                self.state = Load::Loading;
            }
        }
        let answer = self.ctx.source.update(cx, |source, cx| source.home(category, cx));
        self.task = receive(self, answer, cx, Home::arrived);
        cx.notify();
    }

    fn arrived(&mut self, result: Result<Batch<Video>, SharedString>, cx: &mut Context<Self>) {
        match result {
            Ok(batch) => {
                if self.category == 0 {
                    self.ctx.source.read(cx).save_home(&batch.items);
                }
                if self.stale {
                    self.grid.replace(batch);
                } else {
                    self.grid.set(batch);
                }
                self.state = Load::Ready(());
                if self.skip > 0 {
                    self.grid.list.scroll_to(ListOffset {
                        item_ix: std::mem::take(&mut self.skip),
                        offset_in_item: px(0.0),
                    });
                }
            }
            // Saved videos are better than an error.
            Err(_) if self.stale => {}
            Err(why) => self.state = Load::Failed(why),
        }
        self.stale = false;
    }

    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, Load::Failed(_)) {
            self.load(cx);
        }
    }

    pub fn choose(&mut self, category: usize, cx: &mut Context<Self>) {
        if category != self.category {
            self.category = category;
            self.load(cx);
        }
    }

    fn load_more(&mut self, token: Token, cx: &mut Context<Self>) {
        self.grid.footer_changed();
        let answer = self.ctx.source.update(cx, |source, cx| source.more(&token, cx));
        self.more = receive(self, answer, cx, |home, result, _| match result {
            Ok(batch) => home.grid.append(batch),
            Err(_) => home.grid.failed_more(),
        });
        cx.notify();
    }

    fn item(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(token) = self.grid.wants_more(ix) {
            cx.defer_in(window, move |home, _, cx| home.load_more(token, cx));
        }
        let element = match self.grid.item(ix) {
            Item::Row(range) => self.grid.row(range, &self.ctx, cx),
            Item::Header(_) | Item::Footer => self.grid.footer(cx),
        };
        cached(&self.ctx.pictures, element)
    }

    fn chips(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("chips")
            .flex_none()
            .flex()
            .gap(px(8.0))
            .px(px(PAD))
            .py(px(TOP))
            .overflow_x_scroll()
            .track_scroll(&self.chips)
            .children(CATEGORIES.iter().enumerate().map(|(n, name)| {
                widgets::chip(("category", n), *name, n == self.category, cx)
                    .on_click(cx.listener(move |home, _, _, cx| home.choose(n, cx)))
            }))
            .into_any_element()
    }
}

impl Render for Home {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.grid.layout(content_width(window));
        let body = match &self.state {
            Load::Loading => div()
                .px(px(PAD))
                .child(widgets::grid_skeleton(
                    self.grid.columns(),
                    self.grid.card_width(),
                    3,
                ))
                .into_any_element(),
            Load::Failed(why) => {
                let home = cx.entity();
                failed(why.clone(), move |_, cx| {
                    home.update(cx, |home, cx| home.load(cx))
                })
            }
            Load::Ready(()) if self.grid.is_empty() => div()
                .p(px(PAD))
                .child(nothing("No videos", "Choose another category."))
                .into_any_element(),
            Load::Ready(()) => scroller("home-scroll", &self.grid.list, cx.processor(Home::item), cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.chips(cx))
            .child(body)
    }
}
