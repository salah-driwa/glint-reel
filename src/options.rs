//! Command line switches.
//!
//! `--live` reads public pages, `--slow` holds sample data back to show the skeletons. The rest
//! are for screenshots and measurements: `--open <screen>` (with `--id` for a video or channel), `--category <n>`, `--scroll <rows>`,
//! `--light`, `--mask` (hide live names and pictures), `--report` (print counts, never content),
//! `--bench-scroll`, and `--embed` / `--embed-test` (player inside the app window).

#[derive(Default, Debug)]
pub struct Options {
    pub live: bool,
    pub slow: bool,
    pub mask: bool,
    pub report: bool,
    pub light: bool,
    /// Start with the rail open (for screenshots).
    pub rail: bool,
    /// Start with the menu pinned open.
    pub pin: bool,
    /// Play a scripted walk through the app, for recording.
    pub tour: bool,
    /// The longer walk (about a minute) that shows every feature.
    pub tour_long: bool,
    pub embed: bool,
    pub embed_test: bool,
    pub bench_scroll: bool,
    /// A screen to show at launch.
    pub open: Option<String>,
    /// What to type into it, for search and the palette.
    pub query: Option<String>,
    /// A video id or channel address to open directly (`--open watch --id <id>`).
    pub id: Option<String>,
    pub category: usize,
    /// List items to skip at launch.
    pub scroll: usize,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Options {
        let mut options = Options::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--live" => options.live = true,
                "--slow" => options.slow = true,
                "--mask" => options.mask = true,
                "--report" => options.report = true,
                "--light" => options.light = true,
                "--rail" => options.rail = true,
                "--pin" => options.pin = true,
                "--tour" => options.tour = true,
                "--tour-long" => {
                    options.tour = true;
                    options.tour_long = true;
                }
                "--embed" => options.embed = true,
                "--embed-test" => options.embed_test = true,
                "--bench-scroll" => options.bench_scroll = true,
                "--open" => options.open = args.next(),
                "--query" => options.query = args.next(),
                "--id" => options.id = args.next(),
                "--category" => options.category = number(args.next()),
                "--scroll" => options.scroll = number(args.next()),
                other => eprintln!("unknown switch: {other}"),
            }
        }
        options
    }
}

fn number(value: Option<String>) -> usize {
    value.and_then(|v| v.parse().ok()).unwrap_or(0)
}
