//! The player. A sample video is made up: its picture drifts while the time runs, and every
//! control works. A live video plays in the web window, or inside this one with `--embed`.

use std::time::{Duration, Instant};

use glint::components::button::{Button, ButtonVariant};
use glint::components::controls::Slider;
use glint::components::overlays::Tooltip;
use glint::prelude::*;
use gpui::{ClickEvent, EventEmitter, MouseDownEvent, MouseMoveEvent, Render, Stateful, Task};

use crate::app::Ctx;
use crate::data;
use crate::embed::Embed;
use crate::model::{Video, clock, seconds};
use crate::widgets::picture;

const SPEEDS: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 0.5];
/// Controls stay this long after the pointer stops, while playing.
const LINGER: Duration = Duration::from_millis(2500);
const FRAME: Duration = Duration::from_millis(40);

pub enum PlayerEvent {
    Theatre,
    Next,
}

pub struct Player {
    ctx: Ctx,
    video: Video,
    width: f32,
    length: f32,
    position: f32,
    playing: bool,
    volume: f32,
    muted: bool,
    speed: usize,
    /// When the pointer last moved over the player.
    stirred: Instant,
    /// Where the seek bar is, to turn a click into a time.
    track: Bounds<Pixels>,
    dragging: bool,
    /// The web view inside this window, with `--embed`.
    embed: Option<Entity<Embed>>,
    ticker: Option<Task<()>>,
}

impl EventEmitter<PlayerEvent> for Player {}

/// A white round-cornered button over the picture.
fn control(id: &'static str, icon: &'static str) -> Stateful<gpui::Div> {
    let white = hsla(0.0, 0.0, 1.0, 1.0);
    div()
        .id(id)
        .size(px(32.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.18)))
        .child(Icon::new(icon).size(18.0).color(white))
}

impl Player {
    pub fn new(ctx: Ctx, video: Video, embed: Option<Entity<Embed>>, cx: &mut Context<Self>) -> Self {
        let length = seconds(&video.duration).unwrap_or(0) as f32;
        let watched = ctx.library.read(cx).progress(&video.id);
        // A finished video starts again.
        let position = if watched < 0.97 { watched * length } else { 0.0 };
        cx.observe(&ctx.source, |_, _, cx| cx.notify()).detach();
        let mut player = Player {
            ctx,
            video,
            width: 640.0,
            length,
            position,
            playing: false,
            volume: 80.0,
            muted: false,
            speed: 0,
            stirred: Instant::now(),
            track: Bounds::default(),
            dragging: false,
            embed,
            ticker: None,
        };
        if !player.live(cx) {
            player.play(cx);
        }
        player
    }

    fn live(&self, cx: &App) -> bool {
        self.ctx.source.read(cx).is_live()
    }

    /// What the watch page says the video is, once it has been read.
    pub fn describe(&mut self, video: &Video, cx: &mut Context<Self>) {
        let length = seconds(&video.duration).unwrap_or(0) as f32;
        if length > 0.0 {
            self.length = length;
        }
        self.video = video.clone();
        cx.notify();
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    /// How far in, from 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.length > 0.0 {
            self.position / self.length
        } else {
            0.0
        }
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.live(cx) {
            let id = self.video.id.clone();
            let playing = self.ctx.source.read(cx).is_playing(&id);
            self.ctx.source.update(cx, |source, cx| {
                if playing {
                    source.stop_playing(cx);
                } else {
                    source.play(&id, cx);
                }
            });
        } else if self.playing {
            self.pause(cx);
        } else {
            self.play(cx);
        }
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        if self.position >= self.length {
            self.position = 0.0;
        }
        self.playing = true;
        self.stirred = Instant::now();
        self.ticker = Some(cx.spawn(async move |player, cx| {
            let mut last = Instant::now();
            loop {
                cx.background_executor().timer(FRAME).await;
                let now = Instant::now();
                let passed = (now - last).as_secs_f32();
                last = now;
                let going = player.update(cx, |player, cx| {
                    if !player.dragging {
                        player.position =
                            (player.position + passed * SPEEDS[player.speed]).min(player.length);
                        if player.position >= player.length {
                            player.playing = false;
                        }
                    }
                    cx.notify();
                    player.playing
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        }));
        cx.notify();
    }

    pub fn pause(&mut self, cx: &mut Context<Self>) {
        self.playing = false;
        self.ticker = None;
        cx.notify();
    }

    pub fn seek(&mut self, to: f32, cx: &mut Context<Self>) {
        self.position = to.clamp(0.0, self.length);
        self.stirred = Instant::now();
        cx.notify();
    }

    pub fn skip(&mut self, by: f32, cx: &mut Context<Self>) {
        self.seek(self.position + by, cx);
    }

    pub fn turn(&mut self, by: f32, cx: &mut Context<Self>) {
        self.volume = (self.volume + by).clamp(0.0, 100.0);
        self.muted = false;
        self.stirred = Instant::now();
        cx.notify();
    }

    pub fn mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.muted;
        self.stirred = Instant::now();
        cx.notify();
    }

    fn seek_at(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let width = f32::from(self.track.size.width);
        if width > 0.0 {
            let part = (f32::from(x - self.track.origin.x) / width).clamp(0.0, 1.0);
            self.seek(part * self.length, cx);
        }
    }

    /// The picture at the size of the player.
    fn poster(&self) -> String {
        self.video
            .thumbnail
            .replace("/640x360.png", "/1280x720.png")
            .replace("/mqdefault.jpg", "/hqdefault.jpg")
    }

    fn controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = cx.theme().clone();
        let white = hsla(0.0, 0.0, 1.0, 1.0);
        let part = self.progress();
        let player = cx.entity();
        let seek = div()
            .id("seek")
            .relative()
            .w_full()
            .h(px(14.0))
            .flex()
            .items_center()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|player, event: &MouseDownEvent, _, cx| {
                    player.dragging = true;
                    player.seek_at(event.position.x, cx);
                }),
            )
            .child({
                let player = player.clone();
                canvas(
                    move |bounds, _, cx| player.update(cx, |player, _| player.track = bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.0))
                    .rounded_full()
                    .bg(hsla(0.0, 0.0, 1.0, 0.3))
                    .child(div().h_full().w(relative(part)).rounded_full().bg(t.accent))
                    .child(
                        div()
                            .absolute()
                            .left(relative(part))
                            .top(px(-4.0))
                            .ml(px(-6.0))
                            .size(px(12.0))
                            .rounded_full()
                            .bg(t.accent),
                    ),
            );

        let volume = if self.muted { 0.0 } else { self.volume };
        let volume_icon = match volume {
            v if v <= 0.0 => "volume-x",
            v if v < 50.0 => "volume-1",
            _ => "volume-2",
        };
        let speed = SPEEDS[self.speed];
        let row = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                Tooltip::new("play-tip", if self.playing { "Pause (k)" } else { "Play (k)" }).child(
                    control("play", if self.playing { "pause" } else { "play" })
                        .on_click(cx.listener(|player, _, _, cx| player.toggle(cx))),
                ),
            )
            .child(
                Tooltip::new("next-tip", "Next (Shift+N)").child(
                    control("next", "skip-forward")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PlayerEvent::Next))),
                ),
            )
            .child(Tooltip::new("mute-tip", "Mute (m)").child(
                control("mute", volume_icon).on_click(cx.listener(|player, _, _, cx| player.mute(cx))),
            ))
            .child({
                let player = player.clone();
                Slider::new("volume")
                    .range(0.0, 100.0)
                    .value(volume)
                    .width(92.0)
                    .on_change(move |value, _, cx| {
                        let value = *value;
                        player.update(cx, |player, cx| {
                            player.volume = value;
                            player.muted = false;
                            player.stirred = Instant::now();
                            cx.notify();
                        })
                    })
            })
            .child(
                div()
                    .pl(px(6.0))
                    .text_size(px(12.0))
                    .text_color(white)
                    .whitespace_nowrap()
                    .child(format!(
                        "{} / {}",
                        clock(self.position as u32),
                        clock(self.length as u32)
                    )),
            )
            .child(div().flex_1())
            .child(
                Tooltip::new("speed-tip", "Playback speed").child(
                    div()
                        .id("speed")
                        .h(px(28.0))
                        .px(px(9.0))
                        .flex()
                        .items_center()
                        .rounded(px(8.0))
                        .cursor_pointer()
                        .text_size(px(12.0))
                        .text_color(white)
                        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.18)))
                        .child(format!("{speed}x"))
                        .on_click(cx.listener(|player, _, _, cx| {
                            player.speed = (player.speed + 1) % SPEEDS.len();
                            cx.notify();
                        })),
                ),
            )
            .child(
                Tooltip::new("theatre-tip", "Theatre view (t)").child(
                    control("theatre", "rectangle-horizontal")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PlayerEvent::Theatre))),
                ),
            );

        div()
            .id("controls")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .pt(px(28.0))
            .px(px(10.0))
            .pb(px(6.0))
            .flex()
            .flex_col()
            .bg(linear_gradient(
                180.0,
                linear_color_stop(hsla(0.0, 0.0, 0.0, 0.0), 0.0),
                linear_color_stop(hsla(0.0, 0.0, 0.0, 0.78), 1.0),
            ))
            // Presses on the controls must not also pause the video.
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(seek)
            .child(row)
            .into_any_element()
    }

    fn sample_face(&self, height: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let white = hsla(0.0, 0.0, 1.0, 1.0);
        let width = self.width;
        // The picture drifts with the position, so it moves while playing and holds when paused.
        let zoom = 1.0 + 0.05 * (1.0 - (self.position * 0.21).cos());
        let (wide, tall) = (width * zoom, height * zoom);
        let (spare_x, spare_y) = (wide - width, tall - height);
        let x = -spare_x * (0.5 + 0.5 * (self.position * 0.13).sin());
        let y = -spare_y * (0.5 + 0.5 * (self.position * 0.09).cos());
        let mut parts = vec![
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .child(picture(&self.poster(), wide, tall, 0.0, cx))
                .into_any_element(),
        ];
        if let Some(words) = data::caption(&self.video.id) {
            parts.push(
                div()
                    .absolute()
                    .left(px(width * 0.05))
                    .bottom(px(height * 0.24))
                    .text_size(px((width * 0.07).round()))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(white)
                    .child(words)
                    .into_any_element(),
            );
        }
        if !self.playing {
            parts.push(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(hsla(0.0, 0.0, 0.0, 0.25))
                    .child(
                        div()
                            .size(px(68.0))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(hsla(0.0, 0.0, 0.0, 0.65))
                            .child(Icon::new("play").size(28.0).color(white)),
                    )
                    .into_any_element(),
            );
        }
        if !self.playing || self.dragging || self.stirred.elapsed() < LINGER {
            parts.push(self.controls(cx));
        }
        parts
    }

    fn live_face(&self, height: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let white = hsla(0.0, 0.0, 1.0, 1.0);
        let playing = self.ctx.source.read(cx).is_playing(&self.video.id);
        let source = self.ctx.source.clone();
        let buttons = if playing {
            let show = source.clone();
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    Button::new("show-window")
                        .label("Show the window")
                        .icon("app-window")
                        .variant(ButtonVariant::Secondary)
                        .pill()
                        .on_click(move |_, _, cx| show.update(cx, |source, _| source.show_window())),
                )
                .child(
                    Button::new("stop")
                        .label("Stop")
                        .icon("square")
                        .variant(ButtonVariant::Secondary)
                        .pill()
                        .on_click(move |_, _, cx| source.update(cx, |source, cx| source.stop_playing(cx))),
                )
        } else {
            let player = cx.entity();
            div().flex().child(
                Button::new("play-live")
                    .label("Play in the web window")
                    .icon("play")
                    .pill()
                    .on_click(move |_, _, cx| player.update(cx, |player, cx| player.toggle(cx))),
            )
        };
        vec![
            picture(&self.poster(), self.width, height, 0.0, cx)
                .absolute()
                .into_any_element(),
            div()
                .absolute()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.0))
                .bg(hsla(0.0, 0.0, 0.0, 0.5))
                .child(buttons)
                .child(div().text_size(px(12.0)).text_color(white).child(if playing {
                    "Playing in the web window"
                } else {
                    "The video plays in the site's own page"
                }))
                .into_any_element(),
        ]
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width;
        let height = (width * 9.0 / 16.0).round();
        let frame = div()
            .id("player")
            .relative()
            .w(px(width))
            .h(px(height))
            .flex_none()
            .rounded(px(12.0))
            .overflow_hidden()
            .bg(hsla(0.0, 0.0, 0.0, 1.0));
        if let Some(embed) = self.embed.clone() {
            // The web view sits over this box and follows it.
            return frame.child(
                canvas(
                    move |bounds, window, cx| embed.update(cx, |embed, cx| embed.place(bounds, window, cx)),
                    |_, _, _, _| {},
                )
                .size_full(),
            );
        }
        let live = self.live(cx);
        let parts = if live {
            self.live_face(height, cx)
        } else {
            self.sample_face(height, cx)
        };
        frame.children(parts).when(!live, |d| {
            d.cursor_pointer()
                .on_click(cx.listener(|player, event: &ClickEvent, _, cx| {
                    if event.click_count() == 2 {
                        cx.emit(PlayerEvent::Theatre);
                    } else {
                        player.toggle(cx);
                    }
                }))
                .on_mouse_move(cx.listener(|player, event: &MouseMoveEvent, _, cx| {
                    if player.dragging && event.pressed_button == Some(MouseButton::Left) {
                        player.seek_at(event.position.x, cx);
                    } else if player.stirred.elapsed() > Duration::from_millis(200) {
                        player.stirred = Instant::now();
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|player, _, _, _| player.dragging = false),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|player, _, _, _| player.dragging = false),
                )
        })
    }
}
