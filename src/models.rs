//! What the apps show. A page reader posts these as JSON; missing fields stay empty.
//!
//! Counts that a site only gives as text ("1.2M views") stay text.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub handle: String,
    /// Picture address; empty shows initials.
    pub avatar: String,
    pub about: String,
    pub followers: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: Person,
    pub thumbnail: String,
    pub duration: String,
    pub views: String,
    pub published: String,
    pub url: String,
    pub description: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    pub id: String,
    pub author: Person,
    pub text: String,
    pub likes: u64,
    pub posted: String,
}
