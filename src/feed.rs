//! A grid of videos that only builds what is on screen. GPUI's list holds one item per row, with
//! any headers before the rows and one footer after them.

use std::ops::Range;

use glint::prelude::*;
use gpui::{ListAlignment, ListOffset, ListState, list};
use gpui_kit::component::scroll::Scrollbar;

use crate::app::Ctx;
use crate::model::{Batch, Token, Video};
use crate::widgets::{self, GAP, PAD};

/// Cards are never narrower than this.
const NARROWEST: f32 = 270.0;

pub struct Grid {
    pub list: ListState,
    videos: Vec<Video>,
    headers: usize,
    columns: usize,
    card: f32,
    next: Option<Token>,
    loading_more: bool,
    /// Whether the next part should be asked for by scrolling near the end.
    pub more_on_scroll: bool,
}

/// What the list item `ix` of a [`Grid`] is.
pub enum Item {
    Header(usize),
    Row(Range<usize>),
    Footer,
}

impl Grid {
    pub fn new(headers: usize) -> Grid {
        Grid {
            list: ListState::new(headers + 1, ListAlignment::Top, px(300.0)),
            videos: Vec::new(),
            headers,
            columns: 3,
            card: 320.0,
            next: None,
            loading_more: false,
            more_on_scroll: true,
        }
    }

    #[allow(dead_code)] // for screens still to build
    pub fn videos(&self) -> &[Video] {
        &self.videos
    }

    pub fn is_empty(&self) -> bool {
        self.videos.is_empty()
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    pub fn card_width(&self) -> f32 {
        self.card
    }

    fn rows(&self) -> usize {
        self.videos.len().div_ceil(self.columns)
    }

    fn count(&self) -> usize {
        self.headers + self.rows() + 1
    }

    /// Fit the cards into `width`. When the number of columns changes, the video at the top of
    /// the screen stays there.
    pub fn layout(&mut self, width: f32) {
        let width = width - PAD * 2.0;
        let columns = (((width + GAP) / (NARROWEST + GAP)) as usize).max(1);
        self.card = ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
        if columns == self.columns {
            return;
        }
        let top = self.list.logical_scroll_top();
        let first = top
            .item_ix
            .checked_sub(self.headers)
            .map(|row| row * self.columns);
        self.columns = columns;
        self.list.reset(self.count());
        if let Some(first) = first {
            self.list.scroll_to(ListOffset {
                item_ix: self.headers + first / columns,
                offset_in_item: px(0.0),
            });
        }
    }

    /// Show `batch` from the top.
    pub fn set(&mut self, batch: Batch<Video>) {
        self.videos = batch.items;
        self.next = batch.next;
        self.loading_more = false;
        self.list.reset(self.count());
    }

    pub fn clear(&mut self) {
        self.set(Batch::default());
    }

    /// Change the videos without moving what is on screen, for the same page read again.
    pub fn replace(&mut self, batch: Batch<Video>) {
        let old = self.count();
        self.videos = batch.items;
        self.next = batch.next;
        self.loading_more = false;
        let new = self.count();
        let kept = self.headers.min(old.min(new));
        self.list.splice(kept..old, new - kept);
    }

    /// Add the next part under what is there.
    pub fn append(&mut self, batch: Batch<Video>) {
        let old_len = self.videos.len();
        let old_count = self.count();
        let known: std::collections::HashSet<&str> = self.videos.iter().map(|v| v.id.as_str()).collect();
        let fresh: Vec<Video> = batch
            .items
            .into_iter()
            .filter(|v| !known.contains(v.id.as_str()))
            .collect();
        drop(known);
        // A part with nothing new ends the list, or it would be asked for again and again.
        self.next = batch.next.filter(|_| !fresh.is_empty());
        self.videos.extend(fresh);
        self.loading_more = false;
        // The last row may have had room, so it is laid out again with the footer.
        let from = self.headers + old_len / self.columns;
        self.list.splice(from..old_count, self.count() - from);
    }

    /// The next part could not be read; it is asked for again on the next scroll to the end.
    pub fn failed_more(&mut self) {
        self.loading_more = false;
        self.footer_changed();
    }

    /// Lay out the footer again, for its loading skeleton.
    pub fn footer_changed(&mut self) {
        let last = self.count() - 1;
        self.list.splice(last..last + 1, 1);
    }

    /// Lay out a header again after its height changed.
    #[allow(dead_code)] // for screens still to build
    pub fn header_changed(&mut self, header: usize) {
        self.list.remeasure_items(header..header + 1);
    }

    pub fn item(&self, ix: usize) -> Item {
        if ix < self.headers {
            return Item::Header(ix);
        }
        let row = ix - self.headers;
        if row < self.rows() {
            let from = row * self.columns;
            Item::Row(from..(from + self.columns).min(self.videos.len()))
        } else {
            Item::Footer
        }
    }

    /// Call while building item `ix`: gives the token to read when the end is near. The caller
    /// must not touch the list right away, as GPUI is laying it out.
    pub fn wants_more(&mut self, ix: usize) -> Option<Token> {
        if !self.more_on_scroll || self.loading_more || ix + 3 < self.count() {
            return None;
        }
        let token = self.next.clone()?;
        self.loading_more = true;
        Some(token)
    }

    pub fn row(&self, range: Range<usize>, ctx: &Ctx, cx: &App) -> AnyElement {
        div()
            .w_full()
            .flex()
            .gap(px(GAP))
            .px(px(PAD))
            .pb(px(GAP))
            .children(
                self.videos[range.clone()]
                    .iter()
                    .zip(range)
                    .map(|(video, n)| widgets::card(video, n, self.card, ctx, cx)),
            )
            .into_any_element()
    }

    pub fn footer(&self, cx: &App) -> AnyElement {
        if self.loading_more {
            div()
                .px(px(PAD))
                .pb(px(GAP))
                .child(widgets::grid_skeleton(self.columns, self.card, 1))
                .into_any_element()
        } else if self.next.is_none() && !self.videos.is_empty() {
            widgets::end_of_list("You have reached the end", cx)
        } else {
            div().h(px(PAD)).into_any_element()
        }
    }
}

/// A list with a scrollbar, filling what is left of the screen.
pub fn scroller(
    id: &'static str,
    state: &ListState,
    render: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static,
    cx: &App,
) -> AnyElement {
    let t = cx.theme();
    let (rest, over) = (t.fg_subtle.opacity(0.4), t.fg_subtle.opacity(0.7));
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(list(state.clone(), render).size_full())
        .child(Scrollbar::vertical(state).id(id).styles(move |styles| {
            styles
                .thumb(|thumb| thumb.bg(rest).width(px(6.0)))
                .thumb_hover(|thumb| thumb.bg(over).width(px(8.0)))
                .thumb_active(|thumb| thumb.bg(over).width(px(8.0)))
        }))
        .into_any_element()
}
