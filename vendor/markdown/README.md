# markdown (patched)

A copy of [markdown-rs](https://github.com/wooorm/markdown-rs) 1.0.0 (MIT, see
`license`) with faster internals. The public API is
unchanged, and `to_mdast` builds the same trees as the published crate. The three Rust workspaces in this repository
use it through `[patch.crates-io]`.

## What changed

Speed. The published crate takes quadratic time on large tables, quotes and
paragraphs; this copy takes linear time.

- `util/edit_map.rs`: edits are recorded, then sorted and merged once.
- `construct/attention.rs`: emphasis markers are matched with stacks instead of
  repeated scans.
- `parser.rs`: definitions are looked up in a set.
- `tokenizer.rs`: `consume_run` steps over plain text in one go.
- `event.rs`: events are small and `Copy`.
- `subtokenize.rs`: buffers are reused between subtokenizers.
- `util/char.rs`: ASCII skips the Unicode tables.

Crashes. The published crate panics on these:

- `construct/list_item.rs`: a list item right after one with an unclosed code
  fence, such as ` 1. ``` ` followed by `+ next`.
- `construct/heading_setext.rs`: a line of `=` that turns out to be text after
  a heading.
- `construct/document.rs`: a quote with unclosed HTML right after a table.

## Checking a change

The upstream 1.0.0 test suite passes with this source, except for its MDX and
serde tests, which were not run. This project uses neither.

`tools/markdown-compare` generates random Markdown, parses it with this copy
and with the published crate, and reports any difference in the trees,
positions included:

```sh
cd tools/markdown-compare
cargo run --release -- 30 7 # seconds, seed
```

It counts, but does not compare, inputs on which the published crate panics or
builds the malformed tree that the first crash above can also produce.

When a new version of markdown-rs is released, check whether it still needs
these changes before updating the copy.
