//! Search results, as the same grid the home screen uses.

use glint::components::loading::{Load, nothing};
use glint::prelude::*;
use gpui::{Render, Task};

use crate::app::Ctx;
use crate::feed::{Grid, Item, scroller};
use crate::images::cached;
use crate::model::{Batch, Token, Video};
use crate::screens::{content_width, failed};
use crate::source::receive;
use crate::widgets::{self, PAD, TOP};

pub struct Search {
    ctx: Ctx,
    query: String,
    grid: Grid,
    state: Load<()>,
    task: Option<Task<()>>,
    more: Option<Task<()>>,
}

impl Search {
    pub fn new(ctx: Ctx, query: String, cx: &mut Context<Self>) -> Self {
        let mut search = Search {
            ctx,
            query,
            grid: Grid::new(0),
            state: Load::Loading,
            task: None,
            more: None,
        };
        search.load(cx);
        search
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.state = Load::Loading;
        self.grid.clear();
        let query = self.query.clone();
        let answer = self.ctx.source.update(cx, |source, cx| source.search(&query, cx));
        self.task = receive(
            self,
            answer,
            cx,
            |search, result: Result<Batch<Video>, SharedString>, _| match result {
                Ok(batch) => {
                    search.grid.set(batch);
                    search.state = Load::Ready(());
                }
                Err(why) => search.state = Load::Failed(why),
            },
        );
        cx.notify();
    }

    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, Load::Failed(_)) {
            self.load(cx);
        }
    }

    fn load_more(&mut self, token: Token, cx: &mut Context<Self>) {
        self.grid.footer_changed();
        let answer = self.ctx.source.update(cx, |source, cx| source.more(&token, cx));
        self.more = receive(self, answer, cx, |search, result, _| match result {
            Ok(batch) => search.grid.append(batch),
            Err(_) => search.grid.failed_more(),
        });
    }

    fn item(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(token) = self.grid.wants_more(ix) {
            cx.defer_in(window, move |search, _, cx| search.load_more(token, cx));
        }
        let element = match self.grid.item(ix) {
            Item::Row(range) => self.grid.row(range, &self.ctx, cx),
            Item::Header(_) | Item::Footer => self.grid.footer(cx),
        };
        cached(&self.ctx.pictures, element)
    }
}

impl Render for Search {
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
                let search = cx.entity();
                failed(why.clone(), move |_, cx| {
                    search.update(cx, |search, cx| search.load(cx))
                })
            }
            Load::Ready(()) if self.grid.is_empty() => div()
                .p(px(PAD))
                .child(nothing("No results", "Try other words."))
                .into_any_element(),
            Load::Ready(()) => scroller("search-scroll", &self.grid.list, cx.processor(Search::item), cx),
        };
        div().size_full().flex().flex_col().pt(px(TOP)).child(body)
    }
}
