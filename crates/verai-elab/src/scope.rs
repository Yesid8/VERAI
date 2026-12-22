//! The variables in scope.

use std::collections::{HashMap, HashSet};
use verai_core::Id;

/// The variables in scope, innermost last, each with its name in the source and its name in the core.
#[derive(Clone, Default)]
pub(crate) struct Scope {
    names: Vec<(String, Id)>,
    /// Where each source name is in `names`, innermost last.
    places: HashMap<String, Vec<usize>>,
    ids: HashSet<Id>,
}

impl Scope {
    /// Adds a variable. Its core name is different from every other one in scope.
    pub(crate) fn push(&mut self, name: &str, id: Id) {
        let places = self.places.entry(name.to_string()).or_default();
        places.push(self.names.len());
        self.ids.insert(id.clone());
        self.names.push((name.to_string(), id));
    }

    /// How many variables there are.
    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }

    /// Removes the variables after the first `n`.
    pub(crate) fn truncate(&mut self, n: usize) {
        while self.names.len() > n {
            self.pop();
        }
    }

    /// Removes the innermost variable.
    pub(crate) fn pop(&mut self) {
        if let Some((name, id)) = self.names.pop() {
            if let Some(places) = self.places.get_mut(&name) {
                places.pop();
            }
            self.ids.remove(&id);
        }
    }

    fn place(&self, name: &str) -> Option<usize> {
        self.places.get(name)?.last().copied()
    }

    /// The core name of the innermost variable written `name`.
    pub(crate) fn get(&self, name: &str) -> Option<&Id> {
        self.names.get(self.place(name)?).map(|(_, id)| id)
    }

    /// True if a variable written `name` is not one of the first `first`.
    pub(crate) fn has_since(&self, first: usize, name: &str) -> bool {
        self.place(name).is_some_and(|i| i >= first)
    }

    /// True if `id` is the core name of a variable in scope.
    pub(crate) fn has_id(&self, id: &Id) -> bool {
        self.ids.contains(id)
    }
}
