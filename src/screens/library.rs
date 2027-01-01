//! What is kept on this PC: history, Watch later, liked videos and playlists.

use glint::components::actions::IconButton;
use glint::components::button::{Button, ButtonVariant, Size};
use glint::components::loading::nothing;
use glint::components::navigation::{Tabs, TabsVariant};
use glint::prelude::*;
use glint::scroll::ScrollView;
use gpui::Render;

use crate::app::{Ctx, Route};
use crate::images::cached;
use crate::library::ago;
use crate::model::{Video, dotted};
use crate::screens::content_width;
use crate::widgets::{self, GAP, PAD, Row, TOP};

const TABS: [&str; 4] = ["History", "Watch later", "Liked videos", "Playlists"];

pub struct LibraryScreen {
    ctx: Ctx,
    tab: usize,
}

impl LibraryScreen {
    pub fn new(ctx: Ctx, cx: &mut Context<Self>) -> Self {
        cx.observe(&ctx.library, |_, _, cx| cx.notify()).detach();
        let options = &ctx.options;
        let tab = if options.open.as_deref() == Some("library") {
            options.category.min(TABS.len() - 1)
        } else {
            0
        };
        LibraryScreen { ctx, tab }
    }

    pub fn select(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.tab = tab.min(TABS.len() - 1);
        cx.notify();
    }

    fn remove_button(&self, list: &'static str, key: usize, id: String) -> AnyElement {
        let library = self.ctx.library.clone();
        IconButton::new(("remove", key), "x")
            .size(Size::Sm)
            .on_click(move |_, cx| {
                library.update(cx, |library, cx| match list {
                    "history" => library.forget(&id, cx),
                    other => library.remove_from(other, &id, cx),
                });
            })
            .into_any_element()
    }

    fn rows(&self, list: &'static str, videos: Vec<(Video, Option<String>)>, cx: &App) -> AnyElement {
        div()
            .px(px(PAD))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(videos.into_iter().enumerate().map(|(n, (video, note))| {
                let action = self.remove_button(list, n, video.id.clone());
                Row {
                    video: &video,
                    key: n,
                    thumb: 240.0,
                    note,
                    action: Some(action),
                }
                .render(&self.ctx, cx)
            }))
            .into_any_element()
    }

    fn body(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let library = self.ctx.library.read(cx);
        let saved = &library.saved;
        match self.tab {
            0 if saved.history.is_empty() => {
                nothing("No history yet", "Videos you watch show up here.")
            }
            0 => {
                let items = saved
                    .history
                    .iter()
                    .map(|w| {
                        let done = (w.progress * 100.0).round() as u32;
                        let note = dotted([ago(w.at).as_str(), &format!("{done}% watched")]);
                        (w.video.clone(), Some(note))
                    })
                    .collect();
                self.rows("history", items, cx)
            }
            1 if saved.later.is_empty() => nothing(
                "Nothing saved for later",
                "Use the clock on a video to keep it here.",
            ),
            1 => self.rows("later", saved.later.iter().map(|v| (v.clone(), None)).collect(), cx),
            2 if saved.liked.is_empty() => {
                nothing("No liked videos", "Videos you like are kept here.")
            }
            2 => self.rows("liked", saved.liked.iter().map(|v| (v.clone(), None)).collect(), cx),
            _ if saved.playlists.is_empty() => nothing(
                "No playlists",
                "Make one, then add videos with Save on the watch screen.",
            ),
            _ => {
                let width = content_width(window) - PAD * 2.0;
                let columns = (((width + GAP) / (270.0 + GAP)) as usize).max(1);
                let card = ((width - GAP * (columns - 1) as f32) / columns as f32).floor();
                div()
                    .px(px(PAD))
                    .flex()
                    .flex_wrap()
                    .gap(px(GAP))
                    .children(
                        saved
                            .playlists
                            .iter()
                            .enumerate()
                            .map(|(n, p)| widgets::playlist_card(p, n, card, &self.ctx, cx)),
                    )
                    .into_any_element()
            }
        }
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let screen = cx.entity();
        let tabs = Tabs::new("library-tabs")
            .variant(TabsVariant::Pill)
            .selected(self.tab)
            .on_change(move |tab, _, cx| {
                let tab = *tab;
                screen.update(cx, |screen, cx| screen.select(tab, cx))
            });
        let tabs = TABS.iter().fold(tabs, |tabs, name| tabs.tab(*name));
        let library = self.ctx.library.clone();
        let action = match self.tab {
            0 => Some(
                Button::new("clear-history")
                    .label("Clear history")
                    .icon("trash")
                    .variant(ButtonVariant::Secondary)
                    .size(Size::Sm)
                    .on_click(move |_, _, cx| library.update(cx, |library, cx| library.clear_history(cx)))
                    .into_any_element(),
            ),
            3 => {
                let ctx = self.ctx.clone();
                Some(
                    Button::new("new-playlist")
                        .label("New playlist")
                        .icon("plus")
                        .variant(ButtonVariant::Secondary)
                        .size(Size::Sm)
                        .on_click(move |_, window, cx| {
                            let id = ctx.library.update(cx, |library, cx| library.create_playlist(cx));
                            ctx.go(Route::Playlist(id), window, cx);
                        })
                        .into_any_element(),
                )
            }
            _ => None,
        };
        div()
            .w_full()
            .px(px(PAD))
            .py(px(TOP))
            .flex()
            .items_center()
            .justify_between()
            .child(tabs)
            .children(action)
            .into_any_element()
    }
}

impl Render for LibraryScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .flex()
            .flex_col()
            .pb(px(PAD))
            .child(self.toolbar(cx))
            .child(self.body(window, cx));
        div().size_full().flex().flex_col().child(
            ScrollView::new("library-scroll")
                .child(cached(&self.ctx.pictures, content))
                .into_any_element(),
        )
    }
}
