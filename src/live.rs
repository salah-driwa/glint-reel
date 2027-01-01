//! The live source: public video pages, read by `readers/youtube.js` in the web bridge.
//!
//! One web view serves everything, so a new page replaces whatever was still being read. Each
//! request carries a tag that the reader sends back.

use std::collections::HashMap;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::oneshot;
use glint::components::pictures;
use glint::prelude::*;
use glint_web::{Bridge, Config, Event};
use gpui::Task;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::model::{Batch, Comment, Details, Person, Profile, Thread, Token, Video, amount};
use crate::source::Source;

/// What each category chip searches for. A signed-out home page is empty, so "All" is a search too.
pub const SEARCHES: [&str; 11] = [
    "rust programming",
    "programming tutorials",
    "woodworking",
    "home cooking",
    "travel",
    "electronics repair",
    "relaxing piano music",
    "gardening",
    "drawing and painting",
    "science experiments",
    "hiking outdoors",
];

const SITE: &str = "https://www.youtube.com";
const PATIENCE: Duration = Duration::from_secs(25);
/// While the user answers a consent screen.
const ANSWERING: Duration = Duration::from_secs(600);

pub type Reply = Task<Result<Value, SharedString>>;

struct Pending {
    /// The kind of message that answers it.
    kind: &'static str,
    reply: oneshot::Sender<Result<Value, SharedString>>,
}

#[derive(Default)]
pub struct Youtube {
    bridge: Option<Bridge>,
    tag: u32,
    pending: HashMap<u32, Pending>,
    /// The video whose page the web view has open.
    watching: Option<String>,
    playing: bool,
    /// The user has something to answer in the web window.
    asking: bool,
    events: Option<Task<()>>,
}

impl Youtube {
    /// Open `path` of the site, and wait for the message of `kind` it should post.
    pub fn open(&mut self, path: &str, kind: &'static str, cx: &mut Context<Source>) -> Reply {
        let (tag, reply) = self.wait(kind, cx);
        // Only one page can be read at a time: what was still loading is gone.
        self.pending.retain(|waiting, _| *waiting == tag);
        self.watching = path
            .strip_prefix("/watch?v=")
            .map(|rest| rest.split('&').next().unwrap_or_default().to_string());
        self.stop_playing();
        self.load(&tagged(path, tag), cx);
        reply
    }

    /// Run `window.__reel.<call>(tag, ..args)` in the page that is open.
    pub fn call(&mut self, call: &str, args: &[&str], kind: &'static str, cx: &mut Context<Source>) -> Reply {
        let (tag, reply) = self.wait(kind, cx);
        let args: String = args
            .iter()
            .map(|arg| format!(", {}", Value::from(*arg)))
            .collect();
        match &mut self.bridge {
            Some(bridge) => bridge.eval(format!("window.__reel?.{call}({tag}{args})")),
            None => self.finish(tag, Err("The web view is not open.".into())),
        }
        reply
    }

    fn wait(&mut self, kind: &'static str, cx: &mut Context<Source>) -> (u32, Reply) {
        self.tag += 1;
        let tag = self.tag;
        let (sender, answer) = oneshot::channel();
        self.pending.insert(tag, Pending { kind, reply: sender });
        let reply = cx.spawn(async move |source, cx| {
            let mut answer = answer;
            loop {
                let timer = cx.background_executor().timer(PATIENCE);
                match futures::future::select(answer, timer).await {
                    futures::future::Either::Left((reply, _)) => {
                        return reply.unwrap_or_else(|_| Err("Another page was opened.".into()));
                    }
                    futures::future::Either::Right((_, still)) => {
                        // A person may be reading a consent screen.
                        let asking = source.update(cx, |source, _| source.asking()).unwrap_or(false);
                        if !asking {
                            return Err("Nothing came back. Check the connection.".into());
                        }
                        answer = still;
                        cx.background_executor().timer(ANSWERING).await;
                    }
                }
            }
        });
        (tag, reply)
    }

    fn load(&mut self, path: &str, cx: &mut Context<Source>) {
        let url = format!("{SITE}{path}");
        if let Some(bridge) = &mut self.bridge {
            bridge.navigate(url);
            return;
        }
        match start(url, cx) {
            Ok((bridge, events)) => {
                self.bridge = Some(bridge);
                self.events = Some(events);
            }
            Err(error) => self.fail_all(format!("{error:#}").into()),
        }
    }

    fn finish(&mut self, tag: u32, result: Result<Value, SharedString>) {
        if let Some(pending) = self.pending.remove(&tag) {
            let _ = pending.reply.send(result);
        }
    }

    fn fail_all(&mut self, why: SharedString) {
        for (_, pending) in self.pending.drain() {
            let _ = pending.reply.send(Err(why.clone()));
        }
    }

    pub fn asking(&self) -> bool {
        self.asking
    }

    /// Take one event from the bridge; gives the words for the title bar when they change.
    pub fn handle(&mut self, event: Event) -> Option<SharedString> {
        match event {
            Event::Data(message) => {
                let kind = message["kind"].as_str().unwrap_or_default().to_string();
                if kind == "attention" {
                    self.asking = true;
                    if let Some(bridge) = &mut self.bridge {
                        bridge.show();
                    }
                    return Some("Answer in the web window".into());
                }
                // A page that lost its tag on the way answers the oldest request of its kind.
                let tag = message["tag"]
                    .as_u64()
                    .map(|tag| tag as u32)
                    .filter(|tag| self.pending.contains_key(tag))
                    .or_else(|| {
                        let any_kind = kind == "failed";
                        message["tag"].is_null().then(|| {
                            self.pending
                                .iter()
                                .filter(|(_, p)| any_kind || p.kind == kind)
                                .map(|(tag, _)| *tag)
                                .min()
                        })?
                    })?;
                let result = if kind == "failed" {
                    Err(message["why"]
                        .as_str()
                        .unwrap_or("The page could not be read.")
                        .to_string()
                        .into())
                } else {
                    Ok(message)
                };
                self.finish(tag, result);
                if self.asking {
                    self.asking = false;
                }
                if !self.playing
                    && let Some(bridge) = &mut self.bridge
                {
                    bridge.hide();
                }
                Some("Live data".into())
            }
            Event::Failed(why) => {
                self.fail_all(why.into());
                Some("Not connected".into())
            }
            Event::Closed => {
                self.bridge = None;
                self.watching = None;
                self.playing = false;
                self.asking = false;
                self.fail_all("The web view closed.".into());
                Some("The web view closed".into())
            }
            Event::Loaded(_) => None,
        }
    }

    pub fn is_playing(&self, id: &str) -> bool {
        self.playing && self.watching.as_deref() == Some(id)
    }

    /// Play `id` in the web window.
    pub fn play(&mut self, id: &str, cx: &mut Context<Source>) {
        if self.watching.as_deref() == Some(id) && self.bridge.is_some() {
            if let Some(bridge) = &mut self.bridge {
                bridge.eval("window.__reel?.play()");
            }
        } else {
            self.watching = Some(id.to_string());
            self.load(&format!("/watch?v={}&reel_play=1", encode(id)), cx);
        }
        self.playing = true;
        self.show_window();
    }

    pub fn show_window(&mut self) {
        if let Some(bridge) = &mut self.bridge {
            bridge.show();
        }
    }

    pub fn stop_playing(&mut self) {
        if !self.playing {
            return;
        }
        self.playing = false;
        if let Some(bridge) = &mut self.bridge {
            bridge.eval("window.__reel?.pause()");
            bridge.hide();
        }
    }
}

fn start(url: String, cx: &mut Context<Source>) -> anyhow::Result<(Bridge, Task<()>)> {
    let script = glint_web::reader(env!("CARGO_MANIFEST_DIR"), "youtube")
        .ok_or_else(|| anyhow::anyhow!("readers/youtube.js is missing"))?;
    let (bridge, mut events) = Bridge::open(Config {
        url,
        script: Some(script),
        profile: glint::desktop::data_dir("reel").join("profile"),
        visible: false,
        title: "Reel: web view".into(),
    })?;
    let events = cx.spawn(async move |source, cx| {
        while let Some(event) = events.next().await {
            if source
                .update(cx, |source, cx| source.bridge_event(event, cx))
                .is_err()
            {
                break;
            }
        }
    });
    Ok((bridge, events))
}

/// `path` with the tag the reader reads back.
fn tagged(path: &str, tag: u32) -> String {
    let joint = if path.contains('?') { '&' } else { '?' };
    format!("{path}{joint}reel={tag}")
}

pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

// What the reader posts. Everything is untrusted text, parsed into plain structs.

#[derive(Default, Deserialize)]
#[serde(default)]
struct Next {
    call: String,
    token: String,
}

impl Next {
    fn token(next: Option<Next>) -> Option<Token> {
        let next = next?;
        (!next.token.is_empty()).then_some(Token::Live {
            call: next.call,
            token: next.token,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Videos {
    videos: Vec<Video>,
    next: Option<Next>,
}

impl Videos {
    fn batch(self, mask: bool) -> Batch<Video> {
        let mut items = self.videos;
        items.retain(|v| !v.id.is_empty());
        if mask {
            items.iter_mut().for_each(hide);
        }
        Batch {
            items,
            next: Next::token(self.next),
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Watching {
    video: Video,
    likes: String,
    followers: String,
    comment_count: String,
    up_next: Videos,
    comments: Option<Next>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Written {
    id: String,
    author: Person,
    text: String,
    likes: String,
    posted: String,
    replies: u64,
    pinned: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Comments {
    threads: Vec<Written>,
    next: Option<Next>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Channel {
    channel: Person,
    banner: String,
    followers: String,
    video_count: String,
    videos: Vec<Video>,
    next: Option<Next>,
}

fn parse<T: DeserializeOwned + Default>(message: Value) -> T {
    serde_json::from_value(message).unwrap_or_default()
}

/// A number made from an id, so a masked video looks the same each time.
fn seed(id: &str) -> u64 {
    id.bytes()
        .fold(7u64, |n, b| n.wrapping_mul(31).wrapping_add(u64::from(b)))
        % 100_000
}

/// Replace what names or shows a person with placeholders (`--mask`), for screenshots.
fn hide(video: &mut Video) {
    let n = seed(&video.id);
    video.title = format!("A live video title with the words hidden, number {n}");
    video.channel.name = format!("Channel {}", n % 40 + 1);
    video.channel.avatar.clear();
    video.thumbnail = pictures::art_url(n, 640, 360);
    if !video.description.is_empty() {
        video.description = "The description is hidden.\n0:00 Start\n1:00 Middle\n2:00 End".into();
    }
}

pub fn videos(message: Value, mask: bool) -> Batch<Video> {
    parse::<Videos>(message).batch(mask)
}

pub fn details(message: Value, asked: &Video, mask: bool) -> Details {
    let page: Watching = parse(message);
    let mut video = page.video;
    // What the page left out is taken from the card that was clicked.
    let fill = |into: &mut String, from: &str| {
        if into.is_empty() {
            *into = from.to_string();
        }
    };
    fill(&mut video.id, &asked.id);
    fill(&mut video.title, &asked.title);
    fill(&mut video.thumbnail, &asked.thumbnail);
    fill(&mut video.duration, &asked.duration);
    fill(&mut video.views, &asked.views);
    fill(&mut video.published, &asked.published);
    fill(&mut video.url, &asked.url);
    fill(&mut video.channel.name, &asked.channel.name);
    fill(&mut video.channel.handle, &asked.channel.handle);
    fill(&mut video.channel.avatar, &asked.channel.avatar);
    if mask {
        hide(&mut video);
    }
    Details {
        video,
        likes: page.likes,
        followers: page.followers,
        comment_count: page.comment_count,
        up_next: page.up_next.batch(mask),
        comments: Next::token(page.comments),
    }
}

pub fn threads(message: Value, mask: bool) -> Batch<Thread> {
    let page: Comments = parse(message);
    let items = page
        .threads
        .into_iter()
        .enumerate()
        .map(|(n, mut written)| {
            if mask {
                written.author = Person {
                    name: format!("Viewer {}", seed(&written.id) % 500),
                    ..Person::default()
                };
                written.text = "A comment with its words hidden.".repeat(1 + n % 3);
            }
            Thread {
                comment: Comment {
                    id: written.id,
                    author: written.author,
                    text: written.text,
                    likes: amount(&written.likes),
                    posted: written.posted,
                },
                replies: Vec::new(),
                reply_count: written.replies,
                pinned: written.pinned,
            }
        })
        .collect();
    Batch {
        items,
        next: Next::token(page.next),
    }
}

pub fn profile(message: Value, asked: &Person, mask: bool) -> Profile {
    let page: Channel = parse(message);
    let mut person = page.channel;
    if person.name.is_empty() {
        person = asked.clone();
    }
    if person.handle.is_empty() {
        person.handle = asked.handle.clone();
    }
    let mut banner = page.banner;
    if mask {
        let n = seed(&person.handle);
        person.name = format!("Channel {}", n % 40 + 1);
        person.avatar.clear();
        person.about = "The channel's description is hidden.".into();
        banner = pictures::art_url(n, 1600, 320);
    }
    // The videos on a channel's page do not say whose they are.
    let videos = page
        .videos
        .into_iter()
        .map(|mut video| {
            video.channel = person.clone();
            video
        })
        .collect();
    Profile {
        banner,
        followers: page.followers,
        video_count: page.video_count,
        videos: Videos {
            videos,
            next: page.next,
        }
        .batch(mask),
        playlists: Vec::new(),
        person,
    }
}
