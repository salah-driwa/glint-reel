//! One view per screen.

pub mod channel;
pub mod home;
pub mod library;
pub mod playlist;
pub mod search;
pub mod subscriptions;
pub mod watch;

use glint::components::button::{Button, ButtonVariant, Size};
use glint::components::loading::problem;
use glint::prelude::*;

use crate::widgets::PAD;

/// The width a screen has beside the side menu.
pub fn content_width(window: &Window) -> f32 {
    f32::from(window.viewport_size().width) - crate::app::rail_width()
}

/// What went wrong, and a way to try again.
pub fn failed(why: SharedString, retry: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .p(px(PAD))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(div().w_full().child(problem(why)))
        .child(
            Button::new("retry")
                .label("Try again")
                .icon("rotate-cw")
                .variant(ButtonVariant::Secondary)
                .size(Size::Sm)
                .on_click(move |_, window, cx| retry(window, cx)),
        )
        .into_any_element()
}
