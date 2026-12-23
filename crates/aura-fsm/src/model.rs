//! A machine as a graph: its states, its moves, and the states that it can be in.

use aura_precheck::Checked;
use aura_precheck::env::MachineDecl;
use aura_syntax::ast::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A state: the index of the state of each base machine, from left to right.
pub type State = Vec<usize>;

/// How the base machines of a machine are put together.
#[derive(Clone, Debug)]
pub enum Tree {
    /// A base machine, by its index in [`Model::leaves`].
    Leaf(usize),
    /// `A || B`.
    Pair {
        /// A.
        left: Box<Tree>,
        /// B.
        right: Box<Tree>,
        /// The synchronised events.
        sync: BTreeSet<String>,
    },
}

/// A machine and the states that it can be in.
#[derive(Clone, Debug)]
pub struct Model<'a> {
    /// Its structure.
    pub tree: Tree,
    /// Its base machines, from left to right.
    pub leaves: Vec<&'a FsmDecl>,
    /// The graph-reachable states, in the order in which they are found; the first is the initial one.
    pub reached: Vec<State>,
}

/// A step of a machine.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move<'a> {
    /// The event, or `None` for an `after` transition.
    pub event: Option<&'a str>,
    /// The state it leads to.
    pub to: State,
}

/// What a machine does with an event in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Answer {
    /// There is no transition: the event is dropped.
    Never,
    /// Every transition has a guard: the event may be dropped.
    Perhaps,
    /// Some transition is always taken.
    Always,
}

/// The number of states of the machine called `name`, or `None` if it is not declared, or is made of
/// itself.
pub fn size(name: &str, checked: &Checked<'_>) -> Option<usize> {
    let mut leaves = Vec::new();
    build(name, checked, &mut leaves, &mut Vec::new())?;
    let sizes = leaves.iter().map(|f| f.states.len());
    Some(sizes.fold(1, usize::saturating_mul))
}

/// The model of a machine. `None` if a part of it is not declared, a transition names a state that does
/// not exist, or it is a composite with more states than `budget` (UI-607).
pub fn explore<'c, 'a>(
    name: &'c str,
    checked: &Checked<'a>,
    budget: usize,
) -> Option<(&'a str, Model<'a>)> {
    let decl = match checked.env.machines.get(name)?.decl {
        MachineDecl::Base(f) => &f.name.text,
        MachineDecl::Composite(c) => &c.name.text,
    };
    let mut leaves = Vec::new();
    let tree = build(name, checked, &mut leaves, &mut Vec::new())?;
    if leaves.len() > 1 && size(name, checked)? > budget {
        return None;
    }
    let sound = |f: &&FsmDecl| {
        let known = |n: &Name| f.states.iter().any(|s| s.text == n.text);
        !f.states.is_empty() && f.transitions.iter().all(|t| known(&t.from) && known(&t.to))
    };
    if !leaves.iter().all(sound) {
        return None;
    }
    let mut m = Model {
        tree,
        leaves,
        reached: Vec::new(),
    };
    let first: State = vec![0; m.leaves.len()];
    let mut seen = BTreeSet::from([first.clone()]);
    let mut todo = VecDeque::from([first]);
    while let Some(s) = todo.pop_front() {
        for x in m.moves(&s) {
            if seen.insert(x.to.clone()) {
                todo.push_back(x.to);
            }
        }
        m.reached.push(s);
    }
    Some((decl, m))
}

fn build<'a>(
    name: &str,
    checked: &Checked<'a>,
    leaves: &mut Vec<&'a FsmDecl>,
    inside: &mut Vec<String>,
) -> Option<Tree> {
    if inside.iter().any(|n| n == name) {
        return None;
    }
    match checked.env.machines.get(name)?.decl {
        MachineDecl::Base(f) => {
            leaves.push(f);
            Some(Tree::Leaf(leaves.len() - 1))
        }
        MachineDecl::Composite(c) => {
            inside.push(name.to_string());
            let left = build(&c.left.text, checked, leaves, inside)?;
            let right = build(&c.right.text, checked, leaves, inside)?;
            inside.pop();
            Some(Tree::Pair {
                left: left.into(),
                right: right.into(),
                sync: c.sync.iter().map(|n| n.text.clone()).collect(),
            })
        }
    }
}

impl<'a> Model<'a> {
    /// Every step that the machine may take in a state.
    pub fn moves(&self, s: &State) -> Vec<Move<'a>> {
        let mut out = Vec::new();
        self.steps(&self.tree, s, &mut out);
        out
    }

    fn steps(&self, t: &Tree, s: &State, out: &mut Vec<Move<'a>>) {
        match t {
            Tree::Leaf(i) => {
                let f = self.leaves[*i];
                let from = &f.states[s[*i]].text;
                for x in f.transitions.iter().filter(|x| x.from.text == *from) {
                    let Some(k) = f.states.iter().position(|n| n.text == x.to.text) else {
                        continue;
                    };
                    let mut to = s.clone();
                    to[*i] = k;
                    let event = match &x.trigger {
                        Trigger::Event { name, .. } => Some(name.text.as_str()),
                        Trigger::After(_) => None,
                    };
                    out.push(Move { event, to });
                }
            }
            Tree::Pair { left, right, sync } => {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                self.steps(left, s, &mut a);
                self.steps(right, s, &mut b);
                let together = |m: &Move<'_>| m.event.is_some_and(|e| sync.contains(e));
                for x in a.iter().filter(|x| together(x)) {
                    for y in b.iter().filter(|y| y.event == x.event) {
                        // Each half changes only the parts of its own machines.
                        let both = x.to.iter().zip(&y.to).zip(s);
                        let to = both.map(|((p, q), old)| if p == old { *q } else { *p });
                        out.push(Move {
                            event: x.event,
                            to: to.collect(),
                        });
                    }
                }
                out.extend(a.into_iter().filter(|m| !together(m)));
                out.extend(b.into_iter().filter(|m| !together(m)));
            }
        }
    }

    /// What the machine does with an event in a state.
    pub fn answer(&self, s: &State, event: &str) -> Answer {
        self.answers(&self.tree, s, event).unwrap_or(Answer::Never)
    }

    /// `None` if the machine does not declare the event.
    fn answers(&self, t: &Tree, s: &State, event: &str) -> Option<Answer> {
        match t {
            Tree::Leaf(i) => {
                let f = self.leaves[*i];
                if !f.events.iter().any(|e| e.name.text == event) {
                    return None;
                }
                let from = &f.states[s[*i]].text;
                let ours = f.transitions.iter().filter(|x| {
                    let on =
                        matches!(&x.trigger, Trigger::Event { name, .. } if name.text == event);
                    on && x.from.text == *from
                });
                let each = ours.map(|x| match x.guard {
                    None => Answer::Always,
                    Some(_) => Answer::Perhaps,
                });
                Some(each.max().unwrap_or(Answer::Never))
            }
            Tree::Pair { left, right, sync } => {
                let a = self.answers(left, s, event);
                let b = self.answers(right, s, event);
                if sync.contains(event) {
                    Some(a?.min(b?))
                } else {
                    a.or(b)
                }
            }
        }
    }

    /// True if a state matches a pattern.
    pub fn matches(&self, p: &SPat, s: &State) -> bool {
        self.fits(&self.tree, p, s)
    }

    fn fits(&self, t: &Tree, p: &SPat, s: &State) -> bool {
        match (t, &p.kind) {
            (_, SPatKind::Any) => true,
            (Tree::Leaf(i), SPatKind::State(n)) => self.leaves[*i].states[s[*i]].text == n.text,
            (Tree::Pair { left, right, .. }, SPatKind::Pair(a, b)) => {
                self.fits(left, a, s) && self.fits(right, b, s)
            }
            _ => false,
        }
    }

    /// True if the pattern names only states of the machine, in its shape: UI-603 otherwise.
    pub fn knows(&self, p: &SPat) -> bool {
        self.shape(&self.tree, p)
    }

    fn shape(&self, t: &Tree, p: &SPat) -> bool {
        match (t, &p.kind) {
            (_, SPatKind::Any) => true,
            (Tree::Leaf(i), SPatKind::State(n)) => {
                self.leaves[*i].states.iter().any(|s| s.text == n.text)
            }
            (Tree::Pair { left, right, .. }, SPatKind::Pair(a, b)) => {
                self.shape(left, a) && self.shape(right, b)
            }
            _ => false,
        }
    }

    /// A state as a pattern writes it.
    pub fn show(&self, s: &State) -> String {
        self.name(&self.tree, s)
    }

    fn name(&self, t: &Tree, s: &State) -> String {
        match t {
            Tree::Leaf(i) => self.leaves[*i].states[s[*i]].text.clone(),
            Tree::Pair { left, right, .. } => {
                format!("({}, {})", self.name(left, s), self.name(right, s))
            }
        }
    }

    /// The states that are not graph-reachable, in order. For a composite, its dead pairs.
    pub fn dead(&self) -> Vec<State> {
        let reached: BTreeSet<&State> = self.reached.iter().collect();
        let mut out = Vec::new();
        let mut s: State = vec![0; self.leaves.len()];
        loop {
            if !reached.contains(&s) {
                out.push(s.clone());
            }
            // The next state, the last machine first.
            let mut i = s.len();
            loop {
                if i == 0 {
                    return out;
                }
                i -= 1;
                s[i] += 1;
                if s[i] < self.leaves[i].states.len() {
                    break;
                }
                s[i] = 0;
            }
        }
    }

    /// The states that no list of booleans tells apart, for each such group of two or more.
    pub fn alike(&self, seen: &dyn Fn(&State) -> Vec<bool>) -> Vec<Vec<&State>> {
        let mut groups: BTreeMap<Vec<bool>, Vec<&State>> = BTreeMap::new();
        for s in &self.reached {
            groups.entry(seen(s)).or_default().push(s);
        }
        let mut out: Vec<Vec<&State>> = groups.into_values().filter(|g| g.len() > 1).collect();
        out.sort();
        out
    }
}
