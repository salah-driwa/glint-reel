//! What the person keeps in Reel: history, saved videos, playlists and followed channels. All of
//! it stays on this PC: nothing is ever sent to a site.

use std::time::{SystemTime, UNIX_EPOCH};

use glint::desktop as store;
use gpui::Context;
use serde::{Deserialize, Serialize};

use crate::data;
use crate::model::{Person, Playlist, Video, channel_key};

const HISTORY: usize = 200;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Watched {
    pub video: Video,
    /// How far in, from 0 to 1.
    pub progress: f32,
    /// When, in seconds since 1970.
    pub at: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub history: Vec<Watched>,
    pub later: Vec<Video>,
    pub liked: Vec<Video>,
    pub disliked: Vec<String>,
    pub playlists: Vec<Playlist>,
    pub follows: Vec<Person>,
}

pub struct Library {
    pub saved: Saved,
    file: &'static str,
    keep: bool,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// "2 hours ago" for a time saved by [`Library::watched`].
pub fn ago(at: u64) -> String {
    let passed = now().saturating_sub(at);
    let (count, unit) = match passed {
        0..60 => return "just now".into(),
        60..3_600 => (passed / 60, "minute"),
        3_600..86_400 => (passed / 3_600, "hour"),
        _ => (passed / 86_400, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{plural} ago")
}

/// Toggle `video` in `list`; true when it is there now.
fn toggle(list: &mut Vec<Video>, video: &Video) -> bool {
    match list.iter().position(|v| v.id == video.id) {
        Some(at) => {
            list.remove(at);
            false
        }
        None => {
            list.insert(0, video.clone());
            true
        }
    }
}

impl Library {
    /// Live and sample lists are kept apart. `masked` reads and keeps nothing, so a check never
    /// shows real lists or writes placeholders over them.
    pub fn load(live: bool, masked: bool) -> Library {
        let file = if live { "library-live" } else { "library" };
        let saved = match store::load::<Saved>("reel", file).filter(|_| !masked) {
            Some(saved) => saved,
            None if !live => sample(),
            None => Saved::default(),
        };
        Library {
            saved,
            file,
            keep: !masked,
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        if self.keep {
            store::save("reel", self.file, &self.saved);
        }
        cx.notify();
    }

    /// Put `video` at the top of the history.
    pub fn watched(&mut self, video: &Video, progress: f32, cx: &mut Context<Self>) {
        let history = &mut self.saved.history;
        history.retain(|w| w.video.id != video.id);
        history.insert(
            0,
            Watched {
                video: video.clone(),
                progress: progress.clamp(0.0, 1.0),
                at: now(),
            },
        );
        history.truncate(HISTORY);
        self.changed(cx);
    }

    pub fn progress(&self, id: &str) -> f32 {
        self.saved
            .history
            .iter()
            .find(|w| w.video.id == id)
            .map_or(0.0, |w| w.progress)
    }

        pub fn forget(&mut self, id: &str, cx: &mut Context<Self>) {
        self.saved.history.retain(|w| w.video.id != id);
        self.changed(cx);
    }

        pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.saved.history.clear();
        self.changed(cx);
    }

    pub fn is_later(&self, id: &str) -> bool {
        self.saved.later.iter().any(|v| v.id == id)
    }

    pub fn toggle_later(&mut self, video: &Video, cx: &mut Context<Self>) -> bool {
        let now = toggle(&mut self.saved.later, video);
        self.changed(cx);
        now
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.saved.liked.iter().any(|v| v.id == id)
    }

    pub fn is_disliked(&self, id: &str) -> bool {
        self.saved.disliked.iter().any(|d| d == id)
    }

    pub fn toggle_like(&mut self, video: &Video, cx: &mut Context<Self>) -> bool {
        let liked = toggle(&mut self.saved.liked, video);
        if liked {
            self.saved.disliked.retain(|d| d != &video.id);
        }
        self.changed(cx);
        liked
    }

    pub fn toggle_dislike(&mut self, video: &Video, cx: &mut Context<Self>) -> bool {
        let disliked = if self.is_disliked(&video.id) {
            self.saved.disliked.retain(|d| d != &video.id);
            false
        } else {
            self.saved.disliked.push(video.id.clone());
            self.saved.liked.retain(|v| v.id != video.id);
            true
        };
        self.changed(cx);
        disliked
    }

    pub fn follows(&self, person: &Person) -> bool {
        let key = channel_key(person);
        self.saved.follows.iter().any(|p| channel_key(p) == key)
    }

    pub fn toggle_follow(&mut self, person: &Person, cx: &mut Context<Self>) -> bool {
        let following = !self.follows(person);
        if following {
            self.saved.follows.push(person.clone());
        } else {
            let key = channel_key(person).to_string();
            self.saved.follows.retain(|p| channel_key(p) != key);
        }
        self.changed(cx);
        following
    }

    /// A new empty playlist; gives its id.
    pub fn create_playlist(&mut self, cx: &mut Context<Self>) -> String {
        let n = self.saved.playlists.len() + 1;
        let id = format!("mine-{n}-{}", now());
        self.saved.playlists.push(Playlist {
            id: id.clone(),
            title: format!("New playlist {n}"),
            owner: "You".into(),
            videos: Vec::new(),
        });
        self.changed(cx);
        id
    }

    pub fn in_playlist(&self, playlist: usize, id: &str) -> bool {
        self.saved
            .playlists
            .get(playlist)
            .is_some_and(|p| p.videos.iter().any(|v| v.id == id))
    }

    pub fn toggle_in_playlist(&mut self, playlist: usize, video: &Video, cx: &mut Context<Self>) -> bool {
        let Some(playlist) = self.saved.playlists.get_mut(playlist) else {
            return false;
        };
        let now = toggle(&mut playlist.videos, video);
        self.changed(cx);
        now
    }

    /// Take `video` out of Watch later, Liked or a playlist.
        pub fn remove_from(&mut self, list: &str, id: &str, cx: &mut Context<Self>) {
        match list {
            "later" => self.saved.later.retain(|v| v.id != id),
            "liked" => self.saved.liked.retain(|v| v.id != id),
            _ => {
                if let Some(playlist) = self.saved.playlists.iter_mut().find(|p| p.id == list) {
                    playlist.videos.retain(|v| v.id != id);
                }
            }
        }
        self.changed(cx);
    }
}

/// A library that looks lived in, for the first run on sample data.
fn sample() -> Saved {
    let now = now();
    let watched = |i: usize, progress: f32, hours: u64| Watched {
        video: data::video(i),
        progress,
        at: now.saturating_sub(hours * 3600),
    };
    let playlist = |id: &str, title: &str, list: &str, from: usize| Playlist {
        id: id.into(),
        title: title.into(),
        owner: "You".into(),
        videos: data::videos(list, from, 7).items,
    };
    Saved {
        history: vec![
            watched(3, 0.4, 1),
            watched(12, 1.0, 5),
            watched(25, 0.7, 26),
            watched(41, 0.2, 30),
            watched(7, 0.9, 52),
            watched(64, 1.0, 75),
        ],
        later: [14, 33, 58, 71].map(data::video).into(),
        liked: [1, 9, 22, 47, 50].map(data::video).into(),
        disliked: Vec::new(),
        playlists: vec![
            playlist("weekend", "Weekend projects", "home:2", 0),
            playlist("calm", "Calm in the background", "home:6", 2),
            playlist("cook", "To cook", "home:3", 1),
        ],
        follows: [
            "@planeandsimple",
            "@saltandember",
            "@byteharbor",
            "@slowroutes",
            "@quiettape",
        ]
        .iter()
        .filter_map(|handle| data::channel(handle))
        .collect(),
    }
}
