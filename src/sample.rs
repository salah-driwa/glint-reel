//! Made-up people and posts. The same index always gives the same item, so a list of any length
//! can be built on demand.

use crate::models::Person;

const FIRST: [&str; 16] = [
    "Nora", "Ilyas", "Mira", "Teo", "Lina", "Ravi", "Selma", "Jonas", "Amel", "Kenji", "Dalia", "Marco",
    "Yasmin", "Anton", "Priya", "Samir",
];
const LAST: [&str; 13] = [
    "Vale", "Orin", "Marsh", "Quill", "Harrow", "Lune", "Brandt", "Sato", "Ferro", "Noor", "Wilder", "Kade",
    "Bram",
];

pub fn person(i: usize) -> Person {
    let first = FIRST[i % FIRST.len()];
    let last = LAST[(i * 5 + i / FIRST.len()) % LAST.len()];
    Person {
        name: format!("{first} {last}"),
        handle: format!("@{}.{}", first.to_lowercase(), last.to_lowercase()),
        avatar: String::new(),
        about: "Makes things and writes about them.".into(),
        followers: 120 + (i as u64 * 7919) % 48_000,
    }
}
