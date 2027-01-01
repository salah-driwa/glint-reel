//! Reel's sample data: invented channels, videos and comments, the same on every run, so screens
//! can be built and recorded with no network and nobody real on them.

use glint::components::pictures;

use crate::sample;

use crate::model::{
    Batch, Comment, Details, Person, Playlist, Profile, Thread, Token, Video, age, amount, channel_key,
    clock, seconds, short,
};

/// The chips on the home screen; the first is everything.
pub const CATEGORIES: [&str; 11] = [
    "All",
    "Programming",
    "Woodworking",
    "Cooking",
    "Travel",
    "Electronics",
    "Music",
    "Gardening",
    "Art",
    "Science",
    "Outdoors",
];

/// How many videos the sample site has.
const VIDEOS: usize = 240;
const TOPICS: usize = CATEGORIES.len() - 1;
const PER_TOPIC: usize = 8;

struct Maker {
    name: &'static str,
    handle: &'static str,
    about: &'static str,
}

const fn maker(name: &'static str, handle: &'static str, about: &'static str) -> Maker {
    Maker { name, handle, about }
}

/// Two channels for each category.
const MAKERS: [[Maker; 2]; TOPICS] = [
    [
        maker("Byte Harbor", "@byteharbor", "Small programs, measured honestly."),
        maker(
            "Lint and Ladder",
            "@lintandladder",
            "Code reviews of my own old mistakes.",
        ),
    ],
    [
        maker(
            "Plane and Simple",
            "@planeandsimple",
            "Furniture from a shed, one joint at a time.",
        ),
        maker("Kade's Workshop", "@kadesworkshop", "Old tools, new shelves."),
    ],
    [
        maker(
            "Salt and Ember",
            "@saltandember",
            "Weeknight food over real heat.",
        ),
        maker("The Patient Oven", "@patientoven", "Bread, cake and waiting."),
    ],
    [
        maker("Slow Routes", "@slowroutes", "Trains, ferries and long walks."),
        maker("Mira Quill", "@miraquill", "Travel notes from one small bag."),
    ],
    [
        maker("Bench Supply", "@benchsupply", "Repairs and small circuits."),
        maker("Solder Club", "@solderclub", "Electronics for the nervous."),
    ],
    [
        maker("Quiet Tape", "@quiettape", "Calm recordings for long evenings."),
        maker("Ferro Strings", "@ferrostrings", "One instrument at a time."),
    ],
    [
        maker("Small Plot", "@smallplot", "A few square metres, all year."),
        maker("Lune Gardens", "@lunegardens", "Balconies, tubs and windowsills."),
    ],
    [
        maker(
            "Inkwell Studio",
            "@inkwellstudio",
            "Drawing and printing, unhurried.",
        ),
        maker("Teo Marsh", "@teomarsh", "Sketchbooks, clay and paint."),
    ],
    [
        maker("Field Notes Lab", "@fieldnoteslab", "Kitchen table science."),
        maker("Plain Physics", "@plainphysics", "Why things do what they do."),
    ],
    [
        maker("Windward", "@windward", "Wind, water and cold mornings."),
        maker("Switchback", "@switchback", "Walking up, mostly."),
    ],
];

/// A title and the words printed on its picture.
const TITLES: [[(&str, &str); PER_TOPIC]; TOPICS] = [
    [
        (
            "I rewrote my build tool in Rust and measured everything",
            "MEASURED",
        ),
        (
            "A tiny renderer from nothing, explained line by line",
            "FROM ZERO",
        ),
        ("Why your program allocates so much", "ALLOCATIONS"),
        ("Borrow checker errors, drawn as pictures", "DRAWN OUT"),
        ("Building a text editor in one weekend", "48 HOURS"),
        ("The data structure behind very long lists", "BIG LISTS"),
        ("Threads, channels and one very patient queue", ""),
        ("Reading a profiler without guessing", "FLAMEGRAPH"),
    ],
    [
        ("Building a desk from one sheet of plywood", "ONE SHEET"),
        ("Cutting dovetails by hand, slowly", "BY HAND"),
        ("A shelf that hides its own brackets", "HIDDEN"),
        ("Restoring a workbench found in a barn", "BARN FIND"),
        ("Which glue holds when it gets wet", "GLUE TEST"),
        ("Turning a bowl from a storm-fallen branch", ""),
        ("Sharpening with three stones and no gadgets", "SHARP"),
        ("A stool with no screws at all", "NO SCREWS"),
    ],
    [
        (
            "Bread with four ingredients and a lot of patience",
            "4 INGREDIENTS",
        ),
        ("A soup that is better on the second day", "DAY TWO"),
        ("Fresh pasta without a machine", "NO MACHINE"),
        ("Cooking over coals in a very small yard", "OVER COALS"),
        ("One pan dinners that are actually good", "ONE PAN"),
        ("Lemon cake, tested twelve ways", "12 TRIES"),
        ("How to keep herbs alive in the kitchen", ""),
        ("A week of lunches from one shop", "7 LUNCHES"),
    ],
    [
        ("A quiet morning walking the coast path", "COAST PATH"),
        ("Night train across the mountains", "NIGHT TRAIN"),
        ("Three days in a town with one bus", "ONE BUS"),
        ("The island you can only reach at low tide", "LOW TIDE"),
        ("Packing for two weeks in one small bag", "ONE BAG"),
        ("Markets at dawn, before the crowds", ""),
        ("Following an old canal on foot", "120 KM"),
        ("Sleeping in a lighthouse for one night", "LIGHTHOUSE"),
    ],
    [
        ("Restoring a forty year old radio", "IT WORKS?"),
        ("Soldering for people who are afraid of it", "NO FEAR"),
        ("How a printed part fails, layer by layer", "WHY IT BROKE"),
        ("A weather station that runs on one battery", "ONE CELL"),
        ("Reading a circuit board backwards", ""),
        ("Building a keyboard from loose switches", "61 KEYS"),
        ("The cheapest oscilloscope that is still useful", "BUDGET SCOPE"),
        ("Why your charger gets warm", "HEAT"),
    ],
    [
        ("An hour of calm piano for late work", "1 HOUR"),
        ("Recording rain on an old cassette", "ON TAPE"),
        ("Learning one song for thirty days", "30 DAYS"),
        ("Building a synth voice from scratch", ""),
        (
            "Fingerpicking patterns that sound harder than they are",
            "SOUNDS HARD",
        ),
        ("What makes a chord feel sad", "WHY SAD?"),
        ("A cello restored, then played", "RESTORED"),
        ("Slow guitar by an open window", ""),
    ],
    [
        ("The small garden after one year", "ONE YEAR"),
        ("Tomatoes on a balcony, start to harvest", "BALCONY"),
        ("Compost that does not smell", "NO SMELL"),
        ("Planting for bees in a narrow bed", "FOR BEES"),
        ("Rescuing a very unhappy lemon tree", "SAVED"),
        ("Seeds to start while it is still cold", ""),
        ("A pond the size of a washing tub", "TINY POND"),
        ("What the soil told me this spring", ""),
    ],
    [
        ("Sketching buildings in ink, start to finish", "INK ONLY"),
        ("Ten minutes inside a working pottery studio", "POTTERY"),
        ("Watercolour skies, five ways", "5 SKIES"),
        ("Carving and printing a linocut", "LINOCUT"),
        ("Mixing every colour from three tubes", "3 TUBES"),
        ("Filling a whole sketchbook in a month", "30 PAGES"),
        ("Lettering a shop sign by hand", "HAND PAINTED"),
        ("Drawing hands without despair", ""),
    ],
    [
        ("Why the sky is not violet", "NOT VIOLET?"),
        ("Growing crystals on a windowsill", "CRYSTALS"),
        ("Measuring the speed of sound in a park", "343 M/S"),
        ("The mathematics of a bouncing ball", ""),
        ("What lives in a drop of pond water", "UP CLOSE"),
        ("Building a sundial that keeps good time", "SUNDIAL"),
        ("How ice skates actually work", "SLIPPERY"),
        ("Tracking the moon for a whole month", "29 NIGHTS"),
    ],
    [
        ("What I learned flying kites in strong wind", "40 KNOTS"),
        ("A first overnight hike, mistakes included", "MISTAKES"),
        ("Repairing a bicycle at the roadside", "ROADSIDE"),
        ("Reading clouds before the rain", ""),
        ("One winter of cold water swimming", "4\u{b0}C"),
        ("Navigating with paper maps again", "NO GPS"),
        ("The ridge walk everyone warned me about", "THE RIDGE"),
        ("Building a fire in the wet", "WET WOOD"),
    ],
];

/// Later uploads reuse a title with one of these after it.
const AGAIN: [&str; 3] = ["", ", part two", ", one month later"];

/// The category (1..) and title of sample video `i`.
fn place(i: usize) -> (usize, usize, usize) {
    // A stride through the categories, so neighbours in a grid differ.
    const ORDER: [usize; TOPICS] = [0, 2, 3, 1, 7, 4, 6, 9, 8, 5];
    let slot = i / TOPICS;
    (ORDER[i % TOPICS], slot % PER_TOPIC, slot / PER_TOPIC)
}

fn maker_person(maker: &Maker, seed: usize) -> Person {
    Person {
        name: maker.name.into(),
        handle: maker.handle.into(),
        avatar: String::new(),
        about: maker.about.into(),
        followers: 900 + (seed as u64 * 7_919 + 311) % 420_000,
    }
}

pub fn channel(handle: &str) -> Option<Person> {
    MAKERS.iter().enumerate().find_map(|(topic, pair)| {
        pair.iter()
            .enumerate()
            .find(|(_, maker)| maker.handle == handle || maker.name == handle)
            .map(|(n, maker)| maker_person(maker, topic * 2 + n))
    })
}

pub fn channels() -> impl Iterator<Item = Person> {
    (0..TOPICS * 2).map(|n| maker_person(&MAKERS[n / 2][n % 2], n))
}

pub fn video(i: usize) -> Video {
    let (topic, title, round) = place(i);
    let (words, _) = TITLES[topic][title];
    let minutes = 4 + (i * 7) % 23;
    let tail = (i * 13) % 60;
    let duration = if words.starts_with("An hour") {
        clock(3600 + 2 * 60 + 15)
    } else {
        clock((minutes * 60 + tail) as u32)
    };
    let views = 1 + (i * 137) % 940;
    let views = if i % 11 == 3 {
        format!("{}.{}M views", 1 + i % 4, i % 10)
    } else {
        format!("{views}K views")
    };
    let days = 1 + (i * 3) % 28 + round * 47;
    let published = match days {
        1 => "1 day ago".to_string(),
        2..14 => format!("{days} days ago"),
        14..60 => format!("{} weeks ago", days / 7),
        _ => format!("{} months ago", days / 30),
    };
    let pair = title % 2;
    Video {
        // A live id never has a colon, so the two cannot be mistaken for each other.
        id: format!("sample:{i}"),
        title: format!("{words}{}", AGAIN[round % AGAIN.len()]),
        channel: maker_person(&MAKERS[topic][pair], topic * 2 + pair),
        thumbnail: pictures::art_url(i as u64 * 7 + 3, 640, 360),
        duration,
        views,
        published,
        url: String::new(),
        description: String::new(),
    }
}

/// The sample number in an id such as "sample:41".
fn number(id: &str) -> Option<usize> {
    id.strip_prefix("sample:")?.parse().ok()
}

/// The words printed on a sample video's picture.
pub fn caption(id: &str) -> Option<&'static str> {
    let (topic, title, _) = place(number(id)?);
    Some(TITLES[topic][title].1).filter(|words| !words.is_empty())
}

fn topic_of(video: &Video) -> Option<usize> {
    number(&video.id).map(|i| place(i).0)
}

fn everything() -> impl Iterator<Item = Video> {
    (0..VIDEOS).map(video)
}

/// Every video of a sample list, by the names `Token::Sample` carries.
fn list(name: &str) -> Vec<Video> {
    let (kind, rest) = name.split_once(':').unwrap_or((name, ""));
    match kind {
        "home" => match rest.parse::<usize>() {
            Ok(0) | Err(_) => everything().collect(),
            Ok(category) => everything()
                .filter(|v| topic_of(v) == Some(category - 1))
                .collect(),
        },
        "search" => {
            let words: Vec<String> = rest.split_whitespace().map(str::to_lowercase).collect();
            everything()
                .filter(|video| {
                    let topic = topic_of(video).map_or("", |t| CATEGORIES[t + 1]);
                    let text = format!("{} {} {topic}", video.title, video.channel.name).to_lowercase();
                    words.iter().all(|word| text.contains(word))
                })
                .collect()
        }
        "next" => {
            let current = number(rest).map(video);
            let topic = current.as_ref().and_then(topic_of);
            let from = number(rest).unwrap_or(0);
            // The same category first, starting after the video being watched.
            let mut same = Vec::new();
            let mut other = Vec::new();
            for video in (from + 1..VIDEOS).chain(0..from).map(video) {
                if topic_of(&video) == topic {
                    same.push(video);
                } else {
                    other.push(video);
                }
            }
            let mut found = Vec::new();
            let mut same = same.into_iter();
            let mut other = other.into_iter();
            // Two of the same kind, then one of another.
            loop {
                let before = found.len();
                found.extend(same.by_ref().take(2));
                found.extend(other.by_ref().take(1));
                if found.len() == before || found.len() >= 96 {
                    break;
                }
            }
            found
        }
        "channel" => everything().filter(|v| v.channel.handle == rest).collect(),
        _ => Vec::new(),
    }
}

/// `size` videos of the sample list `name`, from `from`.
pub fn videos(name: &str, from: usize, size: usize) -> Batch<Video> {
    let all = list(name);
    let end = (from + size).min(all.len());
    Batch {
        next: (end < all.len()).then(|| Token::Sample(name.to_string(), end)),
        items: all.into_iter().skip(from).take(size).collect(),
    }
}

const CHAPTERS: [[&str; 5]; 3] = [
    [
        "Intro",
        "What we are making",
        "First attempt",
        "The part that went wrong",
        "The result",
    ],
    [
        "Hello",
        "What you need",
        "Step by step",
        "Common mistakes",
        "Finishing up",
    ],
    [
        "Start",
        "The idea",
        "Setting up",
        "The long middle",
        "What I would change",
    ],
];

fn description(video: &Video) -> String {
    let i = number(&video.id).unwrap_or(0);
    let length = seconds(&video.duration).unwrap_or(600);
    let chapters: String = CHAPTERS[i % CHAPTERS.len()]
        .iter()
        .zip([0, 11, 31, 57, 84])
        .map(|(name, percent)| format!("{} {name}\n", clock(length * percent / 100)))
        .collect();
    format!(
        "{}.\n{} In this video: the plan, the first attempt, what went wrong and how it ended.\n\n\
         {chapters}\nEverything here is invented for the sample data of Reel.",
        video.title, video.channel.about
    )
}

pub fn details(video: &Video) -> Details {
    let i = number(&video.id).unwrap_or(0);
    let mut video = video.clone();
    video.description = description(&video);
    let views = amount(&video.views);
    let followers = channel(&video.channel.handle).map_or(video.channel.followers, |c| c.followers);
    Details {
        likes: short(views / 23 + 7),
        followers: format!("{} subscribers", short(followers)),
        comment_count: comment_total(i).to_string(),
        up_next: videos(&format!("next:{}", video.id), 0, 24),
        comments: Some(Token::Sample(format!("comments:{}", video.id), 0)),
        video,
    }
}

const COMMENTS: [&str; 36] = [
    "This made my day.",
    "How long did it take you?",
    "Saving this for the weekend.",
    "The ending surprised me.",
    "Please share more of these.",
    "I tried it and mine fell over, but I learned a lot from picking it up again.",
    "The sound in this one is so calming.",
    "Finally someone explains this without rushing.",
    "I have watched this three times now.",
    "The middle section is where it clicked for me.",
    "Could you do a longer version? I would happily sit through an hour of this.",
    "My grandfather used to do exactly this. Lovely to see it again.",
    "The second attempt was much better than I expected.",
    "Thank you for leaving the mistakes in. It is the most useful part.",
    "What did you use for the music?",
    "I paused to go and try it. Back now. It worked.",
    "Calm, clear and nobody shouting. Perfect.",
    "That one tip near the end saved me a lot of trouble.",
    "Do you have a list of materials somewhere?",
    "This is the video I send to friends now.",
    "I did not expect to care about this and now I do.",
    "The light in that room is beautiful.",
    "Mine took twice as long but it was worth it.",
    "Small suggestion: put the measurements on screen as you go.",
    "Watching this with a cup of tea on a rainy afternoon.",
    "The cat wandering past at the end made it.",
    "I have been putting this off for a year. No more excuses.",
    "Subtitles would help a friend of mine, if you ever have time.",
    "Your explanation of why, and not only how, is rare.",
    "I disagree about the second step, but I see why you did it.",
    "Great pacing. Not a minute wasted.",
    "Did the weather change your plan at all?",
    "I never knew it was supposed to look like that.",
    "Bookmarking this before it gets lost in my list.",
    "Would this work in a much smaller space?",
    "Came for the title, stayed for the whole thing.",
];

const REPLIES: [&str; 10] = [
    "Same here.",
    "Thank you, that helps.",
    "About a week, mostly waiting.",
    "Try going slower at the start.",
    "I had the same problem and it was the angle.",
    "Great tip.",
    "Agreed, more of these please.",
    "It is in the description.",
    "Yes, I tried it and it holds.",
    "Let us know how it goes.",
];

fn comment_total(video: usize) -> usize {
    18 + (video * 37 + 11) % 163
}

/// A spread-out number that stays the same for the same input.
fn mix(a: usize, b: usize) -> usize {
    (a as u64)
        .wrapping_mul(2_654_435_761)
        .wrapping_add((b as u64).wrapping_mul(40_503))
        .rotate_left(13) as usize
        % 1_000_000
}

fn thread(video: &Video, i: usize, n: usize) -> Thread {
    let seed = mix(i, n);
    let pinned = n == 0;
    let mut author = sample::person(seed % 97);
    let mut text = COMMENTS[(seed / 7 + n) % COMMENTS.len()].to_string();
    if pinned {
        author = video.channel.clone();
        text = "Thanks for watching. The list of materials and the timings are in the description.".into();
    }
    let reply_count = match seed % 9 {
        0 => 1,
        1 => 2 + seed % 4,
        _ if pinned => 3,
        _ => 0,
    };
    let replies = (0..reply_count)
        .map(|r| {
            let seed = mix(seed, r + 1);
            let from_channel = r == 0 && seed % 3 == 0;
            Comment {
                id: format!("{}-{n}-{r}", video.id),
                author: if from_channel {
                    video.channel.clone()
                } else {
                    sample::person(seed % 89)
                },
                text: REPLIES[seed % REPLIES.len()].into(),
                likes: (seed % 14) as u64,
                posted: format!("{} days ago", 2 + seed % 5),
            }
        })
        .collect();
    let days = 1 + (n * 7 + seed) % 40;
    Thread {
        comment: Comment {
            id: format!("{}-{n}", video.id),
            author,
            text,
            likes: if pinned {
                480 + (seed % 400) as u64
            } else {
                (seed % 211) as u64
            },
            posted: if days == 1 {
                "1 day ago".into()
            } else {
                format!("{days} days ago")
            },
        },
        replies,
        reply_count: reply_count as u64,
        pinned,
    }
}

/// `size` comment threads of the sample list `name` ("comments:sample:4" or "newest:sample:4"),
/// from `from`.
pub fn threads(name: &str, from: usize, size: usize) -> Batch<Thread> {
    let (order, id) = name.split_once(':').unwrap_or(("comments", name));
    let Some(i) = number(id) else {
        return Batch::default();
    };
    let video = video(i);
    let mut all: Vec<Thread> = (0..comment_total(i)).map(|n| thread(&video, i, n)).collect();
    if order == "newest" {
        all.sort_by_key(|t| age(&t.comment.posted));
    } else {
        all.sort_by_key(|t| (!t.pinned, std::cmp::Reverse(t.comment.likes)));
    }
    let end = (from + size).min(all.len());
    Batch {
        next: (end < all.len()).then(|| Token::Sample(name.to_string(), end)),
        items: all.into_iter().skip(from).take(size).collect(),
    }
}

pub fn profile(person: &Person) -> Profile {
    let person = channel(channel_key(person)).unwrap_or_else(|| person.clone());
    let name = format!("channel:{}", person.handle);
    let all = list(&name);
    let seed = person.handle.bytes().map(u64::from).sum::<u64>();
    let playlists = ["Start here", "The long ones", "Favourites"]
        .iter()
        .enumerate()
        .map(|(n, title)| Playlist {
            id: format!("channel-{}-{n}", person.handle),
            title: (*title).into(),
            owner: person.name.clone(),
            videos: all.iter().skip(n).step_by(3).take(8).cloned().collect(),
        })
        .filter(|playlist| !playlist.videos.is_empty())
        .collect();
    Profile {
        banner: pictures::art_url(seed * 13 + 5, 1600, 320),
        followers: format!("{} subscribers", short(person.followers)),
        video_count: format!("{} videos", all.len()),
        videos: videos(&name, 0, 24),
        playlists,
        person,
    }
}
