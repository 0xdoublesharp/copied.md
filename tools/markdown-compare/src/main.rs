//! Checks that `vendor/markdown` builds the same tree, including positions, as
//! the crates.io release it was copied from.
//!
//! `cargo run --release -- [seconds] [seed] [file...]`

use std::time::{Duration, Instant};

const PIECES: &[&str] = &[
    "a",
    "b ",
    " ",
    "  ",
    "\n",
    "\n",
    "\n\n",
    "  \n",
    "\\\n",
    "\t",
    "*",
    "*",
    "**",
    "***",
    "_",
    "_",
    "__",
    "~",
    "~~",
    "~~~",
    "`",
    "``",
    "```\n",
    "[",
    "]",
    "[a]",
    "[^a]",
    "[a]: /x \"t\"\n",
    "[^a]: ",
    "(/u)",
    "![",
    "](x)",
    "<",
    ">",
    "<b>",
    "</b>",
    "<br>",
    "<!-- c -->",
    "<a@b.c>",
    "https://x.y/z_",
    "www.x.y",
    "me@x.y",
    "|",
    " | ",
    "| a | b |\n|-|:-:|\n",
    "|-|\n",
    "- ",
    "+ ",
    "* ",
    "1. ",
    "2) ",
    "- [ ] ",
    "- [x] ",
    "> ",
    "> ",
    "# ",
    "## ",
    "\n===\n",
    "\n---\n",
    "***\n",
    "    ",
    "&amp;",
    "&#x41;",
    "\\*",
    "\\",
    ".",
    ",",
    "é",
    "“",
    "🎉",
    "\u{a0}",
    "\u{3000}",
    "—",
    "。",
    "\r\n",
    "\r",
    "$",
    ":",
    "!",
];

struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 16).unwrap() % bound
    }
}

fn generate(random: &mut Random) -> String {
    // A small vocabulary makes deep nesting and repeated markers likely.
    let vocabulary: Vec<&str> = (0..=random.below(14))
        .map(|_| PIECES[random.below(PIECES.len())])
        .collect();
    let limit = if random.below(20) == 0 { 400 } else { 40 };
    let length = 1 + random.below(limit);
    (0..length)
        .map(|_| vocabulary[random.below(vocabulary.len())])
        .collect()
}

/// The release nests a list directly in a list when an item ends in unclosed
/// fenced code. Our copy fixes that, so such a tree is not a reference.
fn is_malformed(node: &upstream::mdast::Node) -> bool {
    use upstream::mdast::Node;
    node.children().is_some_and(|children| {
        children.iter().any(|child| {
            matches!((node, child), (Node::List(_), Node::List(_))) || is_malformed(child)
        })
    })
}

macro_rules! parse {
    ($parser:ident, $source:expr, $gfm:expr) => {{
        let options = if $gfm {
            $parser::ParseOptions::gfm()
        } else {
            $parser::ParseOptions::default()
        };
        $parser::to_mdast($source, &options)
    }};
}

enum Outcome {
    Same,
    /// The release builds a malformed tree.
    UpstreamMalformed,
    UpstreamPanics,
    Different(String),
}

fn compare(source: &str) -> Outcome {
    let mut outcome = Outcome::Same;
    for gfm in [true, false] {
        let expected = std::panic::catch_unwind(|| parse!(upstream, source, gfm));
        // Our copy must never panic.
        let Ok(actual) = std::panic::catch_unwind(|| parse!(fast, source, gfm)) else {
            return Outcome::Different(format!(
                "gfm={gfm}: panics (upstream too: {})",
                expected.is_err()
            ));
        };
        let Ok(expected) = expected else {
            outcome = Outcome::UpstreamPanics;
            continue;
        };
        if expected.as_ref().is_ok_and(is_malformed) {
            outcome = Outcome::UpstreamMalformed;
            continue;
        }
        let (expected, actual) = (format!("{expected:?}"), format!("{actual:?}"));
        if expected != actual {
            return Outcome::Different(format!(
                "gfm={gfm}:\n  upstream {expected}\n  fast     {actual}"
            ));
        }
    }
    outcome
}

/// Prints the smallest failing version of the source and exits.
fn fail(source: &str, mut reason: String) -> ! {
    let mut chars: Vec<char> = source.chars().collect();
    let mut size = chars.len().div_ceil(2);
    while size > 0 {
        let mut start = 0;
        while start < chars.len() {
            let end = (start + size).min(chars.len());
            let candidate: Vec<char> = [&chars[..start], &chars[end..]].concat();
            if let Outcome::Different(next) = compare(&candidate.iter().collect::<String>()) {
                (chars, reason) = (candidate, next);
            } else {
                start = end;
            }
        }
        size /= 2;
    }
    println!("{:?}\n{reason}", chars.iter().collect::<String>());
    std::process::exit(1);
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let seconds = arguments.next().map_or(20, |value| value.parse().unwrap());
    let seed = arguments.next().map_or(1, |value| value.parse().unwrap());
    let mut files = arguments.map(|path| std::fs::read_to_string(path).unwrap());
    std::panic::set_hook(Box::new(|_| {}));
    let mut random = Random(seed);
    let start = Instant::now();
    let (mut count, mut malformed, mut panics) = (0_u64, 0_u64, 0_u64);
    while start.elapsed() < Duration::from_secs(seconds) {
        let source = files.next().unwrap_or_else(|| generate(&mut random));
        match compare(&source) {
            Outcome::Same => {}
            Outcome::UpstreamMalformed => malformed += 1,
            Outcome::UpstreamPanics => panics += 1,
            Outcome::Different(reason) => fail(&source, reason),
        }
        count += 1;
    }
    println!(
        "seed {seed}: {} documents match; upstream panics on {panics} more and \
         builds a malformed tree for {malformed}",
        count - panics - malformed
    );
}
