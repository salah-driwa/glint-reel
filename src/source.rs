//! Where the screens get their data: the sample, or public pages read through the web bridge.
//! A screen asks the same way either way, and gets the answer at once or later.

use std::time::Duration;

use glint::desktop as store;
use glint::prelude::*;
use glint_web::Event;
use gpui::Task;

use crate::data;
use crate::live::{self, Youtube};
use crate::model::{Batch, Details, Person, Profile, Thread, Token, Video};

/// How long `--slow` holds sample data back, so the skeletons can be looked at.
const SLOW: Duration = Duration::from_millis(1500);
const PAGE: usize = 24;
const COMMENTS: usize = 20;

pub enum Answer<T> {
    Ready(T),
    Later(Task<Result<T, SharedString>>),
}

/// Hand `answer` to `apply`, now or when it arrives. Dropping the task drops the answer.
pub fn receive<V: 'static, T: 'static>(
    view: &mut V,
    answer: Answer<T>,
    cx: &mut Context<V>,
    apply: impl FnOnce(&mut V, Result<T, SharedString>, &mut Context<V>) + 'static,
) -> Option<Task<()>> {
    match answer {
        Answer::Ready(value) => {
            apply(view, Ok(value), cx);
            cx.notify();
            None
        }
        Answer::Later(task) => Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |view, cx| {
                apply(view, result, cx);
                cx.notify();
            })
            .ok();
        })),
    }
}

pub struct Source {
    live: Option<Youtube>,
    slow: bool,
    mask: bool,
    report: bool,
    /// Where the data comes from, for the title bar.
    status: SharedString,
}

impl Source {
    pub fn new(live: bool, slow: bool, mask: bool, report: bool) -> Source {
        Source {
            live: live.then(Youtube::default),
            slow,
            mask,
            report,
            status: if live { "Live data" } else { "Sample data" }.into(),
        }
    }

    pub fn is_live(&self) -> bool {
        self.live.is_some()
    }

    pub fn status(&self) -> SharedString {
        self.status.clone()
    }

    fn set_status(&mut self, status: impl Into<SharedString>, cx: &mut Context<Self>) {
        let status = status.into();
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }

    fn sample<T: 'static>(&self, value: T, cx: &mut Context<Self>) -> Answer<T> {
        if !self.slow {
            return Answer::Ready(value);
        }
        Answer::Later(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(SLOW).await;
            Ok(value)
        }))
    }

    /// Turn the reader's message into what the screen wants.
    fn read<T: 'static>(
        reply: live::Reply,
        cx: &mut Context<Self>,
        parse: impl FnOnce(serde_json::Value) -> T + 'static,
    ) -> Answer<T> {
        Answer::Later(cx.spawn(async move |_, _| reply.await.map(parse)))
    }

    fn videos(&mut self, reply: live::Reply, cx: &mut Context<Self>) -> Answer<Batch<Video>> {
        let (mask, report) = (self.mask, self.report);
        Self::read(reply, cx, move |message| {
            let batch = live::videos(message, mask);
            if report {
                count_videos(&batch);
            }
            batch
        })
    }

    pub fn home(&mut self, category: usize, cx: &mut Context<Self>) -> Answer<Batch<Video>> {
        let query = live::SEARCHES[category.min(live::SEARCHES.len() - 1)];
        match self.live {
            Some(_) => self.search(query, cx),
            None => self.sample(data::videos(&format!("home:{category}"), 0, PAGE), cx),
        }
    }

    pub fn search(&mut self, query: &str, cx: &mut Context<Self>) -> Answer<Batch<Video>> {
        let Some(live) = &mut self.live else {
            let batch = data::videos(&format!("search:{query}"), 0, PAGE);
            return self.sample(batch, cx);
        };
        let path = format!("/results?search_query={}", live::encode(query));
        let reply = live.open(&path, "videos", cx);
        self.set_status("Loading", cx);
        self.videos(reply, cx)
    }

    /// The next videos of a list.
    pub fn more(&mut self, token: &Token, cx: &mut Context<Self>) -> Answer<Batch<Video>> {
        match (token, &mut self.live) {
            (Token::Sample(list, from), _) => self.sample(data::videos(list, *from, PAGE), cx),
            (Token::Live { call, token }, Some(live)) => {
                let reply = live.call("more", &[call, token], "videos", cx);
                self.videos(reply, cx)
            }
            (Token::Live { .. }, None) => Answer::Ready(Batch::default()),
        }
    }

    pub fn details(&mut self, video: &Video, cx: &mut Context<Self>) -> Answer<Details> {
        let (mask, report) = (self.mask, self.report);
        let Some(live) = &mut self.live else {
            let details = data::details(video);
            return self.sample(details, cx);
        };
        let reply = live.open(&format!("/watch?v={}", live::encode(&video.id)), "watch", cx);
        self.set_status("Loading", cx);
        let asked = video.clone();
        Self::read(reply, cx, move |message| {
            let details = live::details(message, &asked, mask);
            if report {
                eprintln!(
                    "watch: title {}, channel {}, likes {}, followers {}, description {} lines, comments {}",
                    !details.video.title.is_empty(),
                    !details.video.channel.handle.is_empty(),
                    !details.likes.is_empty(),
                    !details.followers.is_empty(),
                    details.video.description.lines().count(),
                    details.comments.is_some(),
                );
                count_videos(&details.up_next);
            }
            details
        })
    }

    /// Comment threads; `newest` reorders the sample, the live page keeps its own order.
    pub fn threads(&mut self, token: &Token, newest: bool, cx: &mut Context<Self>) -> Answer<Batch<Thread>> {
        let (mask, report) = (self.mask, self.report);
        match (token, &mut self.live) {
            (Token::Sample(list, from), _) => {
                let list = match (newest, list.split_once(':')) {
                    (true, Some(("comments", id))) => format!("newest:{id}"),
                    _ => list.clone(),
                };
                self.sample(data::threads(&list, *from, COMMENTS), cx)
            }
            (Token::Live { token, .. }, Some(live)) => {
                let reply = live.call("comments", &[token], "comments", cx);
                Self::read(reply, cx, move |message| {
                    let batch = live::threads(message, mask);
                    if report {
                        eprintln!("comments: {}, next {}", batch.items.len(), batch.next.is_some());
                    }
                    batch
                })
            }
            (Token::Live { .. }, None) => Answer::Ready(Batch::default()),
        }
    }

    pub fn profile(&mut self, person: &Person, cx: &mut Context<Self>) -> Answer<Profile> {
        let (mask, report) = (self.mask, self.report);
        let Some(live) = &mut self.live else {
            let profile = data::profile(person);
            return self.sample(profile, cx);
        };
        if person.handle.is_empty() {
            return Answer::Later(Task::ready(Err("This channel has no address to open.".into())));
        }
        let path: String = person
            .handle
            .split('/')
            .map(|part| live::encode(part).replace("%40", "@"))
            .collect::<Vec<_>>()
            .join("/");
        let reply = live.open(&format!("/{path}/videos"), "channel", cx);
        self.set_status("Loading", cx);
        let asked = person.clone();
        Self::read(reply, cx, move |message| {
            let profile = live::profile(message, &asked, mask);
            if report {
                eprintln!(
                    "channel: name {}, followers {}, video count {}, banner {}",
                    !profile.person.name.is_empty(),
                    !profile.followers.is_empty(),
                    !profile.video_count.is_empty(),
                    !profile.banner.is_empty(),
                );
                count_videos(&profile.videos);
            }
            profile
        })
    }

    /// The first screen as it was last time, for the moment before the page arrives.
    pub fn saved_home(&self) -> Option<Vec<Video>> {
        if !self.is_live() || self.mask {
            return None;
        }
        store::load("reel", "home")
    }

    pub fn save_home(&self, videos: &[Video]) {
        if self.is_live() && !self.mask {
            store::save("reel", "home", &videos);
        }
    }

    pub fn is_playing(&self, id: &str) -> bool {
        self.live.as_ref().is_some_and(|live| live.is_playing(id))
    }

    pub fn asking(&self) -> bool {
        self.live.as_ref().is_some_and(Youtube::asking)
    }

    pub fn play(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            live.play(id, cx);
            cx.notify();
        }
    }

    pub fn show_window(&mut self) {
        if let Some(live) = &mut self.live {
            live.show_window();
        }
    }

    pub fn stop_playing(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = &mut self.live {
            live.stop_playing();
            cx.notify();
        }
    }

    pub fn bridge_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live else { return };
        if self.report
            && let Event::Loaded(_) = &event
        {
            eprintln!("page loaded");
        }
        if let Some(status) = live.handle(event) {
            self.set_status(status, cx);
        }
        cx.notify();
    }
}

fn count_videos(batch: &Batch<Video>) {
    let count = |has: fn(&Video) -> bool| batch.items.iter().filter(|v| has(v)).count();
    eprintln!(
        "videos: {}, channel name {}, channel address {}, avatar {}, length {}, views {}, age {}, next {}",
        batch.items.len(),
        count(|v| !v.channel.name.is_empty()),
        count(|v| !v.channel.handle.is_empty()),
        count(|v| !v.channel.avatar.is_empty()),
        count(|v| !v.duration.is_empty()),
        count(|v| !v.views.is_empty()),
        count(|v| !v.published.is_empty()),
        batch.next.is_some(),
    );
}
