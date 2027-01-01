//! Reel: a video app drawn with Glint. Sample data by default; `--live` reads public video pages
//! through the web bridge.

mod app;
mod data;
mod embed;
mod feed;
mod images;
mod library;
mod live;
mod model;
mod models;
mod options;
mod player;
mod sample;
mod screens;
mod source;
mod widgets;

use glint::theme::Accent;

fn main() {
    if glint_web::run_host_if_requested() {
        return;
    }
    let options = options::Options::parse(std::env::args().skip(1));
    glint::desktop::run("reel", Accent::Rose, move |window, cx| {
        app::Reel::new(options, window, cx)
    });
}
