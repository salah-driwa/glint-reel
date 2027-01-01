//! One playlist: its title and videos, with a way to play it from the top.

use glint::components::actions::IconButton;
use glint::components::button::{Button, ButtonVariant, Size};
use glint::components::loading::nothing;
use glint::prelude::*;
use glint::scroll::ScrollView;
use gpui::Render;

use crate::app::{Ctx, Route};
use crate::images::cached;
use crate::widgets::{PAD, Row, TOP};

pub struct PlaylistScreen {
    ctx: Ctx,
    id: String,
}

impl PlaylistScreen {
    pub fn new(ctx: Ctx, id: String, cx: &mut Context<Self>) -> Self {
        cx.observe(&ctx.library, |_, _, cx| cx.notify()).detach();
        PlaylistScreen { ctx, id }
    }
}

impl Render for PlaylistScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let library = self.ctx.library.read(cx);
        let Some(playlist) = library.saved.playlists.iter().find(|p| p.id == self.id).cloned() else {
            return div()
                .size_full()
                .p(px(PAD))
                .child(nothing("Playlist not found", "It may have been removed."))
                .into_any_element();
        };
        let count = match playlist.videos.len() {
            1 => "1 video".to_string(),
            n => format!("{n} videos"),
        };
        let first = playlist.videos.first().cloned();
        let ctx = self.ctx.clone();
        let header = div()
            .px(px(PAD))
            .py(px(TOP + 4.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(24.0))
                            .font_weight(FontWeight::BOLD)
                            .child(playlist.title.clone()),
                    )
                    .child(
                        div()
                            .text_color(t.fg_subtle)
                            .child(format!("{}  \u{b7}  {count}", playlist.owner)),
                    ),
            )
            .child(
                Button::new("play-all")
                    .label("Play all")
                    .icon("play")
                    .variant(ButtonVariant::Primary)
                    .size(Size::Sm)
                    .pill()
                    .disabled(first.is_none())
                    .on_click(move |_, window, cx| {
                        if let Some(video) = first.clone() {
                            ctx.go(Route::Watch(Box::new(video)), window, cx);
                        }
                    }),
            );
        let body = if playlist.videos.is_empty() {
            div()
                .p(px(PAD))
                .child(nothing(
                    "This playlist is empty",
                    "Add videos with Save on the watch screen.",
                ))
                .into_any_element()
        } else {
            div()
                .px(px(PAD))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(playlist.videos.iter().enumerate().map(|(n, video)| {
                    let (library, list, id) = (self.ctx.library.clone(), self.id.clone(), video.id.clone());
                    let remove = IconButton::new(("remove", n), "x")
                        .size(Size::Sm)
                        .on_click(move |_, cx| {
                            library.update(cx, |library, cx| library.remove_from(&list, &id, cx))
                        })
                        .into_any_element();
                    Row {
                        video,
                        key: n,
                        thumb: 240.0,
                        note: Some(format!("#{}", n + 1)),
                        action: Some(remove),
                    }
                    .render(&self.ctx, cx)
                }))
                .into_any_element()
        };
        let content = div().flex().flex_col().pb(px(PAD)).child(header).child(body);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                ScrollView::new("playlist-scroll")
                    .child(cached(&self.ctx.pictures, content))
                    .into_any_element(),
            )
            .into_any_element()
    }
}
