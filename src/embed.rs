//! `--embed`: WebView2 as a child of the app's own window, placed over the player. `--embed-test`
//! puts a made-up page there instead, so the placing can be checked with nothing real on screen.
//!
//! The web view is a window of its own on top of what GPUI draws: it is hidden under overlays and
//! cannot be clipped by a scrolling list, so the player stays put above the list in this mode.

use glint::prelude::*;
use gpui::Task;
use wry::raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle};
use wry::{Rect, WebContext, WebView, WebViewBuilder, dpi};

/// Fill the view with the site's player and nothing else.
const PLAYER_ONLY: &str = r#"
(() => {
  if (window.top !== window || !/(^|\.)youtube\.com$/.test(location.hostname)) return;
  const style = document.createElement('style');
  style.textContent = `
    #movie_player { position: fixed !important; inset: 0 !important; width: 100vw !important;
      height: 100vh !important; z-index: 2147483647 !important; }
    #movie_player video { width: 100% !important; height: 100% !important; left: 0 !important;
      top: 0 !important; object-fit: contain !important; }
    #masthead-container { display: none !important; }
    html, body { overflow: hidden !important; }`;
  const add = () => document.documentElement.appendChild(style);
  if (document.documentElement) add();
  else document.addEventListener('DOMContentLoaded', add);
})();
"#;

const TEST_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>test</title>
<style>
  html, body { margin: 0; height: 100%; overflow: hidden; font: 600 22px Segoe UI, sans-serif; }
  body { display: flex; flex-direction: column; gap: 10px; align-items: center; justify-content: center;
    color: white; background: linear-gradient(120deg, #7b1fa2, #00838f, #f9a825); background-size: 300% 300%;
    animation: drift 6s ease infinite; }
  small { font-weight: 400; font-size: 14px; opacity: .85; }
  @keyframes drift { 0% { background-position: 0 50% } 50% { background-position: 100% 50% } 100% { background-position: 0 50% } }
</style>
<div>A web view inside the app window</div><small id="t"></small>
<script>setInterval(() => t.textContent = 'running for ' + Math.round(performance.now() / 1000) + ' s', 200)</script>
"#;

/// What the embedded view shows.
pub enum Shown {
    Watch(String),
    Test,
}

/// The app's window, for the web view to be a child of.
struct Parent(RawWindowHandle);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the window outlives the web view, which its own screen drops before it.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}

/// Field order matters: the view has to go before its context.
struct Live {
    view: WebView,
    _context: WebContext,
}

pub struct Embed {
    shown: Option<Shown>,
    live: Option<Live>,
    bounds: Bounds<Pixels>,
    /// Under an overlay, or on a screen that is not on top.
    covered: bool,
    away: bool,
    report: bool,
    task: Option<Task<()>>,
}

fn rect(bounds: Bounds<Pixels>) -> Rect {
    Rect {
        position: dpi::LogicalPosition::new(f32::from(bounds.origin.x), f32::from(bounds.origin.y)).into(),
        size: dpi::LogicalSize::new(f32::from(bounds.size.width), f32::from(bounds.size.height)).into(),
    }
}

impl Embed {
    pub fn new(shown: Shown, report: bool) -> Embed {
        Embed {
            shown: Some(shown),
            live: None,
            bounds: Bounds::default(),
            covered: false,
            away: false,
            report,
            task: None,
        }
    }

    /// The player's box is at `bounds` in this frame. The first time, the web view is made.
    pub fn place(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let moved = bounds != self.bounds;
        self.bounds = bounds;
        if moved && let Some(live) = &self.live {
            let _ = live.view.set_bounds(rect(bounds));
        }
        let Some(shown) = self.shown.take() else {
            return;
        };
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            eprintln!("embed: the window has no handle");
            return;
        };
        let parent = Parent(handle.as_raw());
        // Creating the view runs a message loop of its own, so it happens in a task that holds
        // nothing of GPUI's while it does.
        self.task = Some(cx.spawn(async move |this, cx| {
            let made = make(&parent, shown, bounds);
            this.update(cx, |this, cx| {
                match made {
                    Ok(live) => {
                        if this.report {
                            eprintln!(
                                "embed: web view made, {} x {}",
                                f32::from(bounds.size.width),
                                f32::from(bounds.size.height)
                            );
                        }
                        let _ = live.view.set_bounds(rect(this.bounds));
                        let _ = live.view.set_visible(!this.covered && !this.away);
                        this.live = Some(live);
                    }
                    Err(error) => eprintln!("embed: {error:#}"),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn apply(&self) {
        if let Some(live) = &self.live {
            let _ = live.view.set_visible(!self.covered && !self.away);
        }
    }

    pub fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
        self.apply();
    }

    /// Stop the video and hide, or show the view again.
    pub fn set_away(&mut self, away: bool) {
        self.away = away;
        if away && let Some(live) = &self.live {
            let _ = live
                .view
                .evaluate_script("document.querySelectorAll('video').forEach(v => v.pause())");
        }
        self.apply();
    }
}

fn make(parent: &Parent, shown: Shown, bounds: Bounds<Pixels>) -> wry::Result<Live> {
    let mut context = WebContext::new(Some(glint::desktop::data_dir("reel").join("embed-profile")));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_bounds(rect(bounds))
        .with_focused(false)
        .with_initialization_script(PLAYER_ONLY);
    let builder = match shown {
        Shown::Watch(id) => builder.with_url(format!(
            "https://www.youtube.com/watch?v={}",
            crate::live::encode(&id)
        )),
        Shown::Test => builder.with_html(TEST_PAGE),
    };
    let view = builder.build_as_child(parent)?;
    Ok(Live {
        view,
        _context: context,
    })
}
