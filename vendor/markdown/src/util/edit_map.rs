//! Deal with several changes in events, batching them together.
//!
//! Preferably, changes should be kept to a minimum.
//! Sometimes, it’s needed to change the list of events, because parsing can be
//! messy, and it helps to expose a cleaner interface of events to the compiler
//! and other users.
//! It can also help to merge many adjacent similar events.
//! And, in other cases, it’s needed to parse subcontent: pass some events
//! through another tokenizer and inject the result.

use crate::event::Event;
use alloc::{vec, vec::Vec};

/// Shift `previous` and `next` links according to `jumps`.
///
/// This fixes links in case there are events removed or added between them.
fn shift_links(events: &mut [Event], jumps: &[(usize, usize, usize)]) {
    let mut jump_index = 0;
    let mut index = 0;
    let mut add = 0;
    let mut rm = 0;

    while index < events.len() {
        let rm_curr = rm;

        while jump_index < jumps.len() && jumps[jump_index].0 <= index {
            add = jumps[jump_index].2;
            rm = jumps[jump_index].1;
            jump_index += 1;
        }

        // Ignore items that will be removed.
        if rm > rm_curr {
            index += rm - rm_curr;
        } else {
            if let Some(link) = &events[index].link {
                if let Some(next) = link.next.get() {
                    events[next].link.as_mut().unwrap().previous = (index + add - rm).into();

                    while jump_index < jumps.len() && jumps[jump_index].0 <= next {
                        add = jumps[jump_index].2;
                        rm = jumps[jump_index].1;
                        jump_index += 1;
                    }

                    events[index].link.as_mut().unwrap().next = (next + add - rm).into();
                    index = next;
                    continue;
                }
            }

            index += 1;
        }
    }
}

/// One recorded change.
#[derive(Clone, Copy, Debug)]
struct Edit {
    at: usize,
    remove: usize,
    /// Where the added events are in the buffer.
    add: (usize, usize),
    /// Insert before the additions already recorded at `at`.
    before: bool,
}

/// Tracks a bunch of edits.
///
/// Edits are only recorded here. `consume` sorts and merges them, so adding
/// one does not search the others.
#[derive(Debug)]
pub struct EditMap {
    edits: Vec<Edit>,
    /// Added events of all edits.
    added: Vec<Event>,
    /// Kept for its memory: where moved events go.
    jumps: Vec<(usize, usize, usize)>,
    /// Kept for its memory: events after the first edit.
    tail: Vec<Event>,
}

impl EditMap {
    /// Create a new edit map.
    pub fn new() -> EditMap {
        EditMap {
            edits: vec![],
            added: vec![],
            jumps: vec![],
            tail: vec![],
        }
    }
    /// Create an edit: a remove and/or add at a certain place.
    pub fn add(&mut self, index: usize, remove: usize, add: &[Event]) {
        self.record(index, remove, add, false);
    }
    /// Create an edit: but insert `add` before existing additions.
    pub fn add_before(&mut self, index: usize, remove: usize, add: &[Event]) {
        self.record(index, remove, add, true);
    }
    fn record(&mut self, at: usize, remove: usize, add: &[Event], before: bool) {
        if remove != 0 || !add.is_empty() {
            let start = self.added.len();
            self.added.extend_from_slice(add);
            self.edits.push(Edit {
                at,
                remove,
                add: (start, self.added.len()),
                before,
            });
        }
    }
    /// Done, change the events.
    pub fn consume(&mut self, events: &mut Vec<Event>) {
        if self.edits.is_empty() {
            return;
        }

        // Stable, so edits at one place keep the order they were recorded in.
        self.edits.sort_by_key(|edit| edit.at);

        // Calculate jumps: where items in the current list move to.
        let jumps = &mut self.jumps;
        jumps.clear();
        let mut add_acc = 0;
        let mut remove_acc = 0;
        for edit in &self.edits {
            remove_acc += edit.remove;
            add_acc += edit.add.1 - edit.add.0;
            match jumps.last_mut() {
                Some(jump) if jump.0 == edit.at => *jump = (edit.at, remove_acc, add_acc),
                _ => jumps.push((edit.at, remove_acc, add_acc)),
            }
        }

        shift_links(events, jumps);

        // Everything before the first edit stays where it is.
        let first = self.edits[0].at;
        let tail = &mut self.tail;
        tail.clear();
        tail.extend_from_slice(&events[first..]);
        events.truncate(first);
        events.reserve(tail.len() + add_acc - remove_acc);
        let mut kept = 0;
        let mut index = 0;
        while index < self.edits.len() {
            let at = self.edits[index].at;
            let mut end = index + 1;
            while end < self.edits.len() && self.edits[end].at == at {
                end += 1;
            }
            let edits = &self.edits[index..end];

            events.extend_from_slice(&tail[kept..at - first]);
            kept = at - first;
            for edit in edits.iter().rev().filter(|edit| edit.before) {
                events.extend_from_slice(&self.added[edit.add.0..edit.add.1]);
            }
            for edit in edits {
                kept += edit.remove;
                if !edit.before {
                    events.extend_from_slice(&self.added[edit.add.0..edit.add.1]);
                }
            }
            index = end;
        }
        events.extend_from_slice(&tail[kept..]);
        self.edits.clear();
        self.added.clear();
    }
}
