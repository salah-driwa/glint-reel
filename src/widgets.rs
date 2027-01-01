//! The pieces several screens share: pictures, video cards and rows, chips and skeletons.

use glint::components::data::Avatar;
use glint::components::feedback::Skeleton;
use glint::components::overlays::{Toast, Tooltip, toast};
use glint::prelude::*;
use gpui::{ImageSource, ObjectFit, Stateful, img};

use crate::app::{Ctx, Route};
use crate::data;
use crate::model::{Person, Playlist, Video, dotted};

pub const GAP: f32 = 12.0;
/// Space around a screen's content.
pub const PAD: f32 = 20.0;
/// Space above the first thing on every screen.
pub const TOP: f32 = 8.0;
/// The padding inside a card, which its hover colour fills.
const CARD_PAD: f32 = 6.0;

/// A picture that shimmers until it arrives, cropped to `width` by `height`.
pub fn picture(url: &str, width: f32, height: f32, radius: f32, cx: &App) -> gpui::Div {
    let t = cx.theme();
    let frame = div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(t.surface_raised);
    if url.is_empty() {
        return frame;
    }
    let url = SharedString::from(url.to_string());
    let waiting = url.clone();
    frame.child(
        // The id keeps the loading state between frames; without one no skeleton is drawn.
        img(ImageSource::from(url.clone()))
            .id(url)
            .w(px(width))
            .h(px(height))
            .rounded(px(radius))
            .object_fit(ObjectFit::Cover)
            .with_loading(move || {
                Skeleton::new(waiting.clone())
                    .width(width)
                    .height(height)
                    .radius(radius)
                    .into_any_element()
            })
            .with_fallback(move || {
                div()
                    .w(px(width))
                    .h(px(height))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new("image-off").size(20.0))
                    .into_any_element()
            }),
    )
}

pub fn avatar(person: &Person, size: f32) -> AnyElement {
    let mut avatar = Avatar::new(person.name.clone()).size(size);
    if !person.avatar.is_empty() {
        avatar = avatar.image(ImageSource::from(SharedString::from(person.avatar.clone())));
    }
    avatar.into_any_element()
}

/// A small dark label over a picture.
fn badge(text: String) -> gpui::Div {
    div()
        .absolute()
        .right(px(6.0))
        .bottom(px(6.0))
        .px(px(5.0))
        .py(px(1.0))
        .rounded(px(5.0))
        .bg(hsla(0.0, 0.0, 0.0, 0.8))
        .text_color(hsla(0.0, 0.0, 1.0, 1.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

/// A video's picture with its length, how much of it was watched and, on sample data, the words
/// printed on it.
pub fn thumbnail(video: &Video, width: f32, ctx: &Ctx, radius: f32, cx: &App) -> gpui::Div {
    let height = (width * 9.0 / 16.0).round();
    let white = hsla(0.0, 0.0, 1.0, 1.0);
    let progress = ctx.library.read(cx).progress(&video.id);
    picture(&video.thumbnail, width, height, radius, cx)
        .when_some(data::caption(&video.id).filter(|_| width > 200.0), |d, words| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(height * 0.55))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(hsla(0.0, 0.0, 0.0, 0.0), 0.0),
                        linear_color_stop(hsla(0.0, 0.0, 0.0, 0.6), 1.0),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left(px(width * 0.04))
                    .bottom(px(width * 0.025))
                    .text_size(px((width * 0.072).round()))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(white)
                    .whitespace_nowrap()
                    .child(words),
            )
        })
        .when(!video.duration.is_empty(), |d| {
            d.child(badge(video.duration.clone()))
        })
        .when(progress > 0.0, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .w_full()
                    .h(px(3.0))
                    .bg(hsla(0.0, 0.0, 1.0, 0.35))
                    .child(div().h_full().w(relative(progress)).bg(cx.theme().accent)),
            )
        })
}

/// The channel's name as a link to its page.
pub fn channel_link(person: &Person, id: impl Into<ElementId>, ctx: &Ctx, cx: &App) -> Stateful<gpui::Div> {
    let t = cx.theme();
    let (ink, lit) = (t.fg_muted, t.fg);
    let (ctx, person) = (ctx.clone(), person.clone());
    div()
        .id(id.into())
        .min_w_0()
        .truncate()
        .text_color(ink)
        .cursor_pointer()
        .hover(move |s| s.text_color(lit))
        .child(person.name.clone())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            ctx.go(Route::Channel(Box::new(person.clone())), window, cx);
        })
}

fn open_video(ctx: &Ctx, video: &Video) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let (ctx, video) = (ctx.clone(), video.clone());
    move |_, window, cx| ctx.go(Route::Watch(Box::new(video.clone())), window, cx)
}

/// The button over a thumbnail that keeps a video for later.
fn later_button(video: &Video, key: usize, ctx: &Ctx, cx: &App) -> AnyElement {
    let saved = ctx.library.read(cx).is_later(&video.id);
    let accent = cx.theme().accent;
    let (library, video) = (ctx.library.clone(), video.clone());
    let face = div()
        .id(("later", key))
        .size(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(if saved { accent } else { hsla(0.0, 0.0, 0.0, 0.75) })
        .cursor_pointer()
        .hover(|s| s.opacity(0.85))
        .child(Icon::new("clock").size(16.0).color(hsla(0.0, 0.0, 1.0, 1.0)))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let added = library.update(cx, |library, cx| library.toggle_later(&video, cx));
            let text = if added {
                "Saved to Watch later"
            } else {
                "Removed from Watch later"
            };
            toast(Toast::new(text).icon("clock"), window, cx);
        });
    let words = if saved {
        "Remove from Watch later"
    } else {
        "Watch later"
    };
    Tooltip::new(("later-tip", key), words)
        .child(face)
        .into_any_element()
}

/// A round play mark that fades in over a thumbnail while its card is hovered.
fn play_cue(group: SharedString, width: f32) -> gpui::Div {
    let height = (width * 9.0 / 16.0).round();
    div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(width))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .invisible()
        .group_hover(group, |s| s.visible())
        .child(
            div()
                .size(px(46.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(hsla(0.0, 0.0, 0.0, 0.55))
                .child(Icon::new("play").size(22.0).color(hsla(0.0, 0.0, 1.0, 1.0))),
        )
}

/// A video in a grid, `width` wide including its padding.
pub fn card(video: &Video, key: usize, width: f32, ctx: &Ctx, cx: &App) -> AnyElement {
    let t = cx.theme().clone();
    let inner = width - CARD_PAD * 2.0;
    let group = SharedString::from(format!("card-{key}"));
    let hover = t.surface_raised.opacity(0.7);
    let shadow = t.shadow_md();
    let channel = video.channel.clone();
    let face = (!channel.name.is_empty()).then(|| {
        let (ctx, person) = (ctx.clone(), channel.clone());
        div()
            .id(("card-face", key))
            .flex_none()
            .cursor_pointer()
            .child(avatar(&channel, 34.0))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                ctx.go(Route::Channel(Box::new(person.clone())), window, cx);
            })
    });
    div()
        .id(("card", key))
        .group(group.clone())
        .w(px(width))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(CARD_PAD))
        .rounded(px(14.0))
        .relative()
        .cursor_pointer()
        // The card rises a little and gets a shadow under it.
        .hover(move |s| s.bg(hover).top(px(-3.0)).shadow(shadow))
        .on_click(open_video(ctx, video))
        .child(
            div()
                .relative()
                .child(thumbnail(video, inner, ctx, 10.0, cx))
                .child(play_cue(group.clone(), inner))
                .child(
                    div()
                        .absolute()
                        .top(px(6.0))
                        .right(px(6.0))
                        .invisible()
                        .group_hover(group, |s| s.visible())
                        .child(later_button(video, key, ctx, cx)),
                ),
        )
        .child(
            div().flex().gap(px(10.0)).children(face).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(px(19.0))
                            .h(px(38.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(2)
                            .child(video.title.clone()),
                    )
                    .child(div().flex().text_size(px(12.5)).child(channel_link(
                        &channel,
                        ("card-channel", key),
                        ctx,
                        cx,
                    )))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.fg_subtle)
                            .truncate()
                            .child(dotted([video.views.as_str(), video.published.as_str()])),
                    ),
            ),
        )
        .into_any_element()
}

/// A video as a small row, for the list beside the player.
pub fn compact(video: &Video, key: usize, thumb: f32, ctx: &Ctx, cx: &App) -> AnyElement {
    let t = cx.theme().clone();
    let hover = t.surface_raised.opacity(0.7);
    div()
        .id(("compact", key))
        .w_full()
        .flex()
        .gap(px(10.0))
        .p(px(4.0))
        .rounded(px(12.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(open_video(ctx, video))
        .child(thumbnail(video, thumb, ctx, 8.0, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .child(video.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.fg_muted)
                        .truncate()
                        .child(video.channel.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.fg_subtle)
                        .truncate()
                        .child(dotted([video.views.as_str(), video.published.as_str()])),
                ),
        )
        .into_any_element()
}

/// A video as a wide row with its details, for search results and the library.
pub struct Row<'a> {
    pub video: &'a Video,
    pub key: usize,
    pub thumb: f32,
    /// A line under the channel, such as when it was watched.
    pub note: Option<String>,
    /// A button at the end of the row.
    pub action: Option<AnyElement>,
}

impl Row<'_> {
    pub fn render(self, ctx: &Ctx, cx: &App) -> AnyElement {
        let t = cx.theme().clone();
        let Row {
            video,
            key,
            thumb,
            note,
            action,
        } = self;
        let hover = t.surface_raised.opacity(0.7);
        let wide = thumb >= 260.0;
        let snippet = video.description.lines().next().unwrap_or_default().to_string();
        div()
            .id(("row", key))
            .w_full()
            .flex()
            .gap(px(14.0))
            .p(px(6.0))
            .rounded(px(14.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(open_video(ctx, video))
            .child(thumbnail(video, thumb, ctx, 10.0, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(if wide { 6.0 } else { 3.0 }))
                    .child(
                        div()
                            .text_size(px(if wide { 16.0 } else { 14.0 }))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_clamp(2)
                            .child(video.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.fg_subtle)
                            .truncate()
                            .child(dotted([video.views.as_str(), video.published.as_str()])),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .py(px(if wide { 4.0 } else { 0.0 }))
                            .text_size(px(12.5))
                            .when(wide && !video.channel.name.is_empty(), |d| {
                                d.child(avatar(&video.channel, 24.0))
                            })
                            .child(channel_link(&video.channel, ("row-channel", key), ctx, cx)),
                    )
                    .when(wide && !snippet.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.fg_subtle)
                                .line_clamp(2)
                                .child(snippet),
                        )
                    })
                    .when_some(note, |d, note| {
                        d.child(div().text_size(px(12.0)).text_color(t.fg_subtle).child(note))
                    }),
            )
            .children(action)
            .into_any_element()
    }
}

/// A playlist in a grid: its first picture with the number of videos over it.
pub fn playlist_card(playlist: &Playlist, key: usize, width: f32, ctx: &Ctx, cx: &App) -> AnyElement {
    let t = cx.theme().clone();
    let inner = width - CARD_PAD * 2.0;
    let height = (inner * 9.0 / 16.0).round();
    let cover = playlist.videos.first().map_or("", |v| v.thumbnail.as_str());
    let hover = t.surface_raised.opacity(0.7);
    let count = match playlist.videos.len() {
        1 => "1 video".to_string(),
        count => format!("{count} videos"),
    };
    let (ctx, id) = (ctx.clone(), playlist.id.clone());
    div()
        .id(("playlist", key))
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .p(px(CARD_PAD))
        .rounded(px(14.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(move |_, window, cx| ctx.go(Route::Playlist(id.clone()), window, cx))
        .child(
            picture(cover, inner, height, 10.0, cx).child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .w(px(inner * 0.36))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(4.0))
                    .bg(hsla(0.0, 0.0, 0.0, 0.72))
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .child(Icon::new("list-video").size(20.0).color(hsla(0.0, 0.0, 1.0, 1.0)))
                    .child(div().text_size(px(11.5)).child(count)),
            ),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(playlist.title.clone()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.fg_subtle)
                .child(playlist.owner.clone()),
        )
        .into_any_element()
}

/// One choice in a row of filters. The chosen one is tinted; nothing else changes.
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    chosen: bool,
    cx: &App,
) -> Stateful<gpui::Div> {
    let t = cx.theme();
    let (fill, ink) = if chosen {
        (t.soft(Tone::Accent), t.accent)
    } else {
        (t.surface_raised, t.fg)
    };
    let over = if chosen {
        t.accent.opacity(0.26)
    } else {
        motion::mix(t.surface_raised, t.fg, 0.08)
    };
    div()
        .id(id.into())
        .flex_none()
        .h(px(30.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .rounded(px(9.0))
        .bg(fill)
        .text_color(ink)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| s.bg(over))
        .child(label.into())
}

fn bar(id: String, width: f32, height: f32) -> Skeleton {
    Skeleton::new(SharedString::from(id)).width(width).height(height)
}

/// Rows of cards that are on their way, shaped like [`card`].
pub fn grid_skeleton(columns: usize, width: f32, rows: usize) -> AnyElement {
    let inner = width - CARD_PAD * 2.0;
    let height = (inner * 9.0 / 16.0).round();
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .children((0..rows).map(|row| {
            div().flex().gap(px(GAP)).children((0..columns).map(|column| {
                let n = row * columns + column;
                div()
                    .w(px(width))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .p(px(CARD_PAD))
                    .child(bar(format!("sk-card-{n}"), inner, height).radius(10.0))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(Skeleton::new(SharedString::from(format!("sk-face-{n}"))).circle(34.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(bar(format!("sk-title-{n}"), inner - 60.0, 13.0))
                                    .child(bar(format!("sk-meta-{n}"), inner * 0.5, 11.0))
                                    .child(bar(format!("sk-age-{n}"), inner * 0.35, 11.0)),
                            ),
                    )
            }))
        }))
        .into_any_element()
}

/// Rows on their way, shaped like [`Row`] or [`compact`].
pub fn rows_skeleton(id: &str, count: usize, thumb: f32) -> AnyElement {
    let height = (thumb * 9.0 / 16.0).round();
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .children((0..count).map(|n| {
            div()
                .flex()
                .gap(px(12.0))
                .p(px(4.0))
                .child(bar(format!("{id}-picture-{n}"), thumb, height).radius(10.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.0))
                        .child(bar(format!("{id}-title-{n}"), (thumb * 1.1).min(360.0), 13.0))
                        .child(bar(format!("{id}-meta-{n}"), thumb * 0.6, 11.0))
                        .child(bar(format!("{id}-age-{n}"), thumb * 0.45, 11.0)),
                )
        }))
        .into_any_element()
}

/// Lines of text on their way.
pub fn bars(id: &str, widths: &[f32]) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(9.0))
        .children(
            widths
                .iter()
                .enumerate()
                .map(|(n, width)| bar(format!("{id}-bar-{n}"), *width, 12.0)),
        )
        .into_any_element()
}

/// Comments on their way.
pub fn rows_skeleton_faces(id: &str, count: usize) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .py(px(8.0))
        .children((0..count).map(|n| {
            div()
                .flex()
                .gap(px(12.0))
                .child(Skeleton::new(SharedString::from(format!("{id}-face-{n}"))).circle(36.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(bar(format!("{id}-name-{n}"), 140.0, 11.0))
                        .child(bar(format!("{id}-text-{n}"), 380.0, 12.0))
                        .child(bar(format!("{id}-more-{n}"), 240.0, 12.0)),
                )
        }))
        .into_any_element()
}

/// The quiet line at the end of a list that has nothing more.
pub fn end_of_list(words: &str, cx: &App) -> AnyElement {
    div()
        .w_full()
        .flex()
        .justify_center()
        .py(px(24.0))
        .text_size(px(12.0))
        .text_color(cx.theme().fg_subtle)
        .child(words.to_string())
        .into_any_element()
}
