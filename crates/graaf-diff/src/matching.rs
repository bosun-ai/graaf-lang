use crate::{Change, Edit};
use serde_json::Value;
use std::{collections::HashMap, hash::Hash};

/// At most one partner per original position, in both directions.
pub(crate) struct Matching {
    next: Vec<Option<usize>>,
    previous: Vec<Option<usize>>,
}

impl Matching {
    /// Match identical occurrences first, then pair remaining payloads of each
    /// identity in declaration order. Never depend on hash table iteration.
    pub fn new<K: Eq + Hash>(before: &[K], after: &[K], old: &[Value], new: &[Value]) -> Self {
        let mut pairs = Self {
            next: vec![None; before.len()],
            previous: vec![None; after.len()],
        };
        pairs.pair(before.iter().zip(old), after.iter().zip(new));
        if pairs.next.contains(&None) && pairs.previous.contains(&None) {
            pairs.pair(before.iter(), after.iter());
        }
        pairs
    }

    fn pair<K: Eq + Hash>(
        &mut self,
        before: impl Iterator<Item = K>,
        after: impl ExactSizeIterator<Item = K> + DoubleEndedIterator,
    ) {
        let mut first = HashMap::with_capacity(after.len());
        // Build a stack per key in one flat buffer, including singletons.
        let mut following = vec![None; after.len()];
        for (j, key) in after.enumerate().rev() {
            if self.previous[j].is_none() {
                following[j] = first.insert(key, j);
            }
        }
        for (i, key) in before.enumerate() {
            if self.next[i].is_some() {
                continue;
            }
            if let Some(slot) = first.get_mut(&key) {
                let j = *slot;
                if let Some(next) = following[j] {
                    *slot = next;
                } else {
                    first.remove(&key);
                }
                self.next[i] = Some(j);
                self.previous[j] = Some(i);
            }
        }
    }

    /// Emit changes to existing records first, then additions and any change in relative order.
    pub fn report(
        &self,
        collection: &'static str,
        old: Vec<Value>,
        mut new: Vec<Value>,
        change: impl Fn(Edit) -> Change,
        out: &mut Vec<Change>,
    ) {
        for (i, before) in old.into_iter().enumerate() {
            let edit = match self.next[i] {
                Some(j) if before == new[j] => continue,
                Some(j) => Edit::Updated {
                    before_index: i,
                    after_index: j,
                    before,
                    after: new[j].take(),
                },
                None => Edit::Removed {
                    index: i,
                    value: before,
                },
            };
            out.push(change(edit));
        }
        for (index, value) in new.into_iter().enumerate() {
            if self.previous[index].is_none() {
                out.push(change(Edit::Added { index, value }));
            }
        }
        if !self.previous.iter().flatten().is_sorted() {
            out.push(Change::Reorder {
                collection,
                before_indices: self.previous.iter().flatten().copied().collect(),
            });
        }
    }
}
