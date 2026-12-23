//! The static dependency graph (3.3): what each derived signal reads, and in which order they are
//! evaluated.

use aura_precheck::types::Type;
use aura_precheck::{Checked, Region, RegionKind};
use aura_syntax::ast::*;
use aura_syntax::{Diag, UiCode};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use verai_syntax::Span;

/// A signal, a derived signal or a signal prop.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    /// One of module scope.
    Module(String),
    /// One of the component.
    Own(String),
}

impl Node {
    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Node::Module(n) | Node::Own(n) => n,
        }
    }
}

/// The graph of a component template, or that of the module.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    /// The component; `None` for the graph of the module.
    pub component: Option<String>,
    /// The derived signals in source order, each with where it is declared.
    pub derived: Vec<(Node, Span)>,
    /// reads(d) for each derived signal d, with where each is read.
    pub reads: BTreeMap<Node, BTreeMap<Node, Span>>,
}

/// The graph of the module, and that of each component in source order.
pub fn graphs(program: &Program, checked: &Checked<'_>) -> Vec<Graph> {
    let mut module = Graph::default();
    let mut templates = Vec::new();
    for d in &program.decls {
        match &d.kind {
            DeclKind::Ext(AuraDecl::Derive(s)) => {
                let node = Node::Module(s.name.text.clone());
                module.derived.push((node, s.name.span));
            }
            DeclKind::Ext(AuraDecl::Component(c)) => {
                let mut g = Graph {
                    component: Some(c.name.text.clone()),
                    ..Graph::default()
                };
                for s in &c.state {
                    if let StateKind::Derive(d) = &s.kind {
                        g.derived
                            .push((Node::Own(d.name.text.clone()), d.name.span));
                    }
                }
                templates.push(g);
            }
            _ => {}
        }
    }
    let defs = defs(checked);
    for r in &checked.regions {
        let (RegionKind::Derive, Some(name)) = (r.kind, r.name) else {
            continue;
        };
        let own = own_signals(program, r.component);
        let mut reads: BTreeMap<Node, Span> = BTreeMap::new();
        for (n, at, _) in &r.reads {
            let node = if own.contains(n.as_str()) {
                Node::Own(n.clone())
            } else {
                Node::Module(n.clone())
            };
            reads.entry(node).or_insert(*at);
        }
        for d in reached(r, &defs) {
            for (n, at, _) in &d.reads {
                reads.entry(Node::Module(n.clone())).or_insert(*at);
            }
        }
        match r.component {
            None => {
                module.reads.insert(Node::Module(name.text.clone()), reads);
            }
            Some(c) => {
                if let Some(g) = templates
                    .iter_mut()
                    .find(|g| g.component.as_deref() == Some(c))
                {
                    g.reads.insert(Node::Own(name.text.clone()), reads);
                }
            }
        }
    }
    templates.insert(0, module);
    templates
}

/// The signals, derived signals and signal props that a component declares.
fn own_signals<'a>(program: &'a Program, component: Option<&str>) -> BTreeSet<&'a str> {
    let mut out = BTreeSet::new();
    for d in &program.decls {
        let DeclKind::Ext(AuraDecl::Component(c)) = &d.kind else {
            continue;
        };
        if component != Some(c.name.text.as_str()) {
            continue;
        }
        for p in &c.props {
            if let PropKind::Signal { .. } = p.kind {
                out.insert(p.name.text.as_str());
            }
        }
        for s in &c.state {
            if let StateKind::Signal(s) | StateKind::Derive(s) = &s.kind {
                out.insert(s.name.text.as_str());
            }
        }
        break;
    }
    out
}

type Defs<'c, 'a> = BTreeMap<&'c str, &'c Region<'a>>;

fn defs<'c, 'a>(checked: &'c Checked<'a>) -> Defs<'c, 'a> {
    checked
        .regions
        .iter()
        .filter(|r| r.kind == RegionKind::Def)
        .filter_map(|r| Some((r.name?.text.as_str(), r)))
        .collect()
}

/// The definitions that a region names, and those that they name, and so on: the least fixpoint of 3.3.
fn reached<'c, 'a>(from: &Region<'a>, defs: &Defs<'c, 'a>) -> Vec<&'c Region<'a>> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut out = Vec::new();
    let mut todo: VecDeque<&str> = from.calls.iter().map(|(n, _)| n.as_str()).collect();
    while let Some(n) = todo.pop_front() {
        let Some((name, d)) = defs.get_key_value(n) else {
            continue;
        };
        if seen.insert(name) {
            out.push(*d);
            todo.extend(d.calls.iter().map(|(n, _)| n.as_str()));
        }
    }
    out
}

impl Graph {
    fn successors(&self, i: usize, index: &BTreeMap<&Node, usize>) -> Vec<usize> {
        let reads = self.reads.get(&self.derived[i].0);
        reads
            .into_iter()
            .flat_map(|r| r.keys())
            .filter_map(|n| index.get(n).copied())
            .collect()
    }

    fn index(&self) -> BTreeMap<&Node, usize> {
        let nodes = self.derived.iter().enumerate();
        nodes.map(|(i, (n, _))| (n, i)).collect()
    }

    /// The derived signals in the order of evaluation: each after those it reads, and otherwise as in the
    /// source. Those on a cycle, and those that read one, are left out.
    pub fn order(&self) -> Vec<&Node> {
        let index = self.index();
        let n = self.derived.len();
        let mut waits = vec![0usize; n];
        let mut readers = vec![Vec::new(); n];
        for (i, w) in waits.iter_mut().enumerate() {
            for s in self.successors(i, &index) {
                *w += 1;
                readers[s].push(i);
            }
        }
        let mut ready: BTreeSet<usize> = (0..n).filter(|i| waits[*i] == 0).collect();
        let mut out = Vec::new();
        while let Some(i) = ready.pop_first() {
            out.push(&self.derived[i].0);
            for r in &readers[i] {
                waits[*r] -= 1;
                if waits[*r] == 0 {
                    ready.insert(*r);
                }
            }
        }
        out
    }

    /// UI-402, once for each strongly connected component with a cycle.
    pub fn cycles(&self) -> Vec<Diag> {
        let index = self.index();
        let next: Vec<Vec<usize>> = (0..self.derived.len())
            .map(|i| self.successors(i, &index))
            .collect();
        let mut out = Vec::new();
        for mut scc in components(&next) {
            scc.sort_unstable();
            let first = scc[0];
            if scc.len() == 1 && !next[first].contains(&first) {
                continue;
            }
            out.push(self.cycle(&shortest(first, &next)));
        }
        out
    }

    /// The diagnostic of a cycle, given as the signals on it, the first not repeated.
    fn cycle(&self, path: &[usize]) -> Diag {
        let name = |i: usize| self.derived[i].0.name();
        let mut shown: Vec<&str> = path.iter().map(|i| name(*i)).collect();
        shown.push(name(path[0]));
        let msg = format!(
            "these derived signals depend on themselves: {}",
            shown.join(" -> ")
        );
        let mut d = Diag::new(UiCode::Ui402, self.derived[path[0]].1, msg);
        for (k, i) in path.iter().enumerate() {
            let to = &self.derived[path[(k + 1) % path.len()]].0;
            let at = self.reads.get(&self.derived[*i].0).and_then(|r| r.get(to));
            let note = format!("`{}` reads `{}`", name(*i), to.name());
            d = d.with_note(at.copied(), note);
        }
        d.with_note(
            None,
            "every branch counts, also one that is never taken (3.3): split a conditional into two \
             derived signals, so that each reads only what it needs",
        )
    }
}

/// Tarjan's algorithm, without recursion: the strongly connected components of a graph.
fn components(next: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = next.len();
    let (mut index, mut low) = (vec![usize::MAX; n], vec![0; n]);
    let mut on = vec![false; n];
    let (mut stack, mut out, mut count) = (Vec::new(), Vec::new(), 0);
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        // Each entry is a node and the number of its edges already followed.
        let mut work = vec![(root, 0)];
        while let Some((v, k)) = work.pop() {
            if k == 0 {
                index[v] = count;
                low[v] = count;
                count += 1;
                stack.push(v);
                on[v] = true;
            } else {
                // The node of the edge before is finished.
                let w = next[v][k - 1];
                if on[w] {
                    low[v] = low[v].min(low[w]);
                }
            }
            if let Some(&w) = next[v].get(k) {
                work.push((v, k + 1));
                if index[w] == usize::MAX {
                    work.push((w, 0));
                }
                continue;
            }
            if low[v] == index[v] {
                let mut scc = Vec::new();
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    scc.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(scc);
            }
        }
    }
    out
}

/// The shortest cycle through `from`, which is on one.
fn shortest(from: usize, next: &[Vec<usize>]) -> Vec<usize> {
    let mut before: BTreeMap<usize, usize> = BTreeMap::new();
    let mut todo = VecDeque::from([from]);
    while let Some(v) = todo.pop_front() {
        for &w in &next[v] {
            if w == from {
                let mut path = vec![v];
                while let Some(p) = path.last().filter(|p| **p != from) {
                    path.push(before[p]);
                }
                path.reverse();
                return path;
            }
            if let Entry::Vacant(e) = before.entry(w) {
                e.insert(v);
                todo.push_back(w);
            }
        }
    }
    vec![from]
}

/// UI-407: a derived signal, or a definition that one reaches, reads a signal or names a prop whose
/// type contains a function that may read signals the body does not name (3.1).
pub fn functions(checked: &Checked<'_>) -> Vec<Diag> {
    let defs = defs(checked);
    let mut done: BTreeSet<&str> = BTreeSet::new();
    let mut out = Vec::new();
    for r in checked
        .regions
        .iter()
        .filter(|r| r.kind == RegionKind::Derive)
    {
        report(checked, r, None, &mut out);
        for d in reached(r, &defs) {
            if d.name.is_some_and(|n| done.insert(&n.text)) {
                report(checked, d, r.name, &mut out);
            }
        }
    }
    out
}

fn report(checked: &Checked<'_>, r: &Region<'_>, by: Option<&Name>, out: &mut Vec<Diag>) {
    let effectful = |t: &Type| matches!(t, Type::Fun(_, _, row) if !row.is_empty());
    let signals = r.reads.iter().map(|x| (x, "the signal"));
    let props = r.props.iter().map(|x| (x, "the prop"));
    for ((name, at, ty), what) in signals.chain(props) {
        if !checked.env.contains(ty, &effectful) {
            continue;
        }
        let msg = format!(
            "{what} `{name}` has the type {ty}: a function in it may read signals that this derived \
             signal does not name"
        );
        let mut d = Diag::new(UiCode::Ui407, *at, msg);
        if let Some(by) = by {
            let note = format!("the derived signal `{}` reaches this definition", by.text);
            d = d.with_note(Some(by.span), note);
        }
        out.push(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_and_shortest_cycles() {
        // 0 -> 1 -> 2 -> 0, 2 -> 1, 3 -> 3, 4 -> 0, 5
        let next = vec![vec![1], vec![2], vec![0, 1], vec![3], vec![0], vec![]];
        let mut all = components(&next);
        all.iter_mut().for_each(|c| c.sort_unstable());
        all.sort();
        assert_eq!(all, [vec![0, 1, 2], vec![3], vec![4], vec![5]]);
        assert_eq!(shortest(0, &next), [0, 1, 2]);
        assert_eq!(shortest(1, &next), [1, 2]);
        assert_eq!(shortest(3, &next), [3]);
    }

    #[test]
    fn a_long_chain_needs_no_stack() {
        let next: Vec<Vec<usize>> = (0..200_000).map(|i| vec![(i + 1) % 200_000]).collect();
        assert_eq!(components(&next).len(), 1);
    }
}
