//! # quilt-cycle
//!
//! A garbage collector where the 5 Quilt opcodes ARE the GC boundary.
//!
//! Layer 5 of the polyformalism: the 5 opcodes materialize as the
//! garbage collection boundary.
//!
//! | Opcode | GC role |
//! |--------|---------|
//! | BIND   | Allocates a cell |
//! | LINK   | Updates the reachability graph |
//! | EFFECT | Logs the name of its inverse on collect |
//! | VIEW   | Is a read barrier |
//! | TICK   | Triggers the collector |
//!
//! The insight: reachability is not a runtime implementation detail.
//! It IS the link graph. The same LINK that declares a dependency
//! declares a reference. Collecting unreachable cells is traversing
//! the link graph from roots — nothing more.
//!
//! ## Example
//!
//! ```
//! use quilt_cycle::Gc;
//!
//! let mut gc = Gc::new();
//! gc.bind("root_cell", Some("alive"), true); // root = always reachable
//! gc.bind("child", Some("also alive"), false);
//! gc.bind("orphan", Some("gonna die"), false);
//! gc.link("root_cell", "child");
//!
//! let collected = gc.tick();
//! assert_eq!(collected, 1); // orphan collected
//! assert_eq!(gc.live_count(), 2);
//! ```

use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// Cell
// ---------------------------------------------------------------------------

/// A cell managed by the GC.
#[derive(Debug, Clone)]
pub struct Cell {
    /// The cell name.
    pub name: String,
    /// The cell's payload.
    pub value: Option<String>,
    /// Names of cells this cell links to (outgoing references).
    pub links: HashSet<String>,
    /// Names of cells that link to this cell (incoming references).
    pub linked_from: HashSet<String>,
    /// Optional inverse function name (run on collect).
    pub effect_inverse: Option<String>,
    /// Whether the cell has been viewed (viewed cells stay alive).
    pub view_history: Vec<String>,
    /// Whether the cell is currently alive.
    pub alive: bool,
}

impl Cell {
    fn new(name: &str, value: Option<&str>) -> Self {
        Self {
            name: name.to_string(),
            value: value.map(|s| s.to_string()),
            links: HashSet::new(),
            linked_from: HashSet::new(),
            effect_inverse: None,
            view_history: Vec::new(),
            alive: true,
        }
    }
}

// ---------------------------------------------------------------------------
// GC
// ---------------------------------------------------------------------------

/// The garbage collector. Owns all cells, tracks roots, collects
/// unreachable cells on TICK.
#[derive(Debug, Default)]
pub struct Gc {
    /// All live cells by name.
    pub cells: HashMap<String, Cell>,
    /// Root cells (always reachable).
    pub roots: HashSet<String>,
    /// Total tick count.
    pub tick_count: u64,
    /// Total collection passes that collected at least one cell.
    pub collections: u64,
    /// Log of (cell_name, inverse_name) for inverses run during collection.
    pub inverses_run: Vec<(String, String)>,
}

impl Gc {
    /// Create an empty GC.
    pub fn new() -> Self {
        Self::default()
    }

    /// BIND: allocate a cell. If `root` is true, the cell is always reachable.
    ///
    /// Binding a name that already exists sets its value and keeps its links,
    /// inverse, view history and root mark.
    pub fn bind(&mut self, name: &str, value: Option<&str>, root: bool) -> &mut Cell {
        if root {
            self.roots.insert(name.to_string());
        }
        let cell = self
            .cells
            .entry(name.to_string())
            .or_insert_with(|| Cell::new(name, None));
        cell.value = value.map(str::to_string);
        cell
    }

    /// LINK: connect two cells. Creates empty cells for missing endpoints.
    /// This link is a *reference* — it keeps `b` alive as long as `a` is alive.
    pub fn link(&mut self, a: &str, b: &str) {
        if !self.cells.contains_key(a) {
            self.bind(a, None, false);
        }
        if !self.cells.contains_key(b) {
            self.bind(b, None, false);
        }
        self.cells.get_mut(a).unwrap().links.insert(b.to_string());
        self.cells
            .get_mut(b)
            .unwrap()
            .linked_from
            .insert(a.to_string());
    }

    /// EFFECT: register a named inverse on a cell. The inverse is a label, not
    /// a closure: no code runs. The name is logged in `inverses_run` when the
    /// cell is collected.
    pub fn effect(&mut self, target: &str, inverse_name: &str) {
        if !self.cells.contains_key(target) {
            self.bind(target, None, false);
        }
        self.cells.get_mut(target).unwrap().effect_inverse = Some(inverse_name.to_string());
    }

    /// VIEW: the read barrier. Returns the cell's value and records the view.
    /// A viewed cell counts as "in use": it and everything it links to survive
    /// collection for as long as its `view_history` is not empty. Clear that
    /// field to release it.
    pub fn view(&mut self, target: &str, viewer: &str) -> Option<&str> {
        let cell = self.cells.get_mut(target)?;
        cell.view_history.push(viewer.to_string());
        cell.value.as_deref()
    }

    /// TICK: advance time and trigger collection. Returns the number of
    /// cells collected.
    pub fn tick(&mut self) -> usize {
        self.tick_count += 1;
        self.collect()
    }

    /// Find all cells transitively reachable from `start`.
    pub fn reachable(&self, start: &str) -> HashSet<String> {
        let mut seen = HashSet::new();
        if !self.cells.contains_key(start) {
            return seen;
        }
        let mut queue = vec![start.to_string()];
        while let Some(cur) = queue.pop() {
            if seen.contains(&cur) {
                continue;
            }
            seen.insert(cur.clone());
            if let Some(cell) = self.cells.get(&cur) {
                for nxt in &cell.links {
                    if !seen.contains(nxt) {
                        queue.push(nxt.clone());
                    }
                }
            }
        }
        seen
    }

    /// Collect all unreachable cells. Returns the number collected.
    ///
    /// A cell is reachable if:
    /// 1. It is a root, OR
    /// 2. It has been VIEWed (the read barrier says it's in use), OR
    /// 3. It is transitively reachable via LINK from a cell of kind 1 or 2.
    pub fn collect(&mut self) -> usize {
        // Compute the alive set: everything reachable from roots and viewed cells.
        let mut alive: HashSet<String> = HashSet::new();
        let mut queue: Vec<&str> = self.roots.iter().map(String::as_str).collect();
        queue.extend(
            self.cells
                .values()
                .filter(|cell| !cell.view_history.is_empty())
                .map(|cell| cell.name.as_str()),
        );
        while let Some(name) = queue.pop() {
            if let Some(cell) = self.cells.get(name) {
                if alive.insert(name.to_string()) {
                    queue.extend(cell.links.iter().map(String::as_str));
                }
            }
        }

        // Collect everything not in the alive set, in name order so that the
        // inverse log is the same on every run.
        let mut to_collect: Vec<String> = self
            .cells
            .keys()
            .filter(|k| !alive.contains(*k))
            .cloned()
            .collect();
        to_collect.sort();

        for name in &to_collect {
            if let Some(cell) = self.cells.get(name) {
                if let Some(inv) = &cell.effect_inverse {
                    self.inverses_run.push((name.clone(), inv.clone()));
                }
            }
            self.cells.remove(name);
        }
        for cell in self.cells.values_mut() {
            cell.linked_from.retain(|from| alive.contains(from));
        }

        if !to_collect.is_empty() {
            self.collections += 1;
        }
        to_collect.len()
    }

    /// Explicitly drop a cell. Runs the cell's own inverse (cleanup), then
    /// the inverses of cells that point INTO the target (so they can release
    /// their references). Returns the total number of inverses recorded.
    pub fn drop_cell(&mut self, target: &str) -> usize {
        if !self.cells.contains_key(target) {
            return 0;
        }
        let mut n = 0;

        // 1. Run the target's own inverse.
        if let Some(cell) = self.cells.get(target) {
            if let Some(inv) = &cell.effect_inverse {
                self.inverses_run.push((target.to_string(), inv.clone()));
                n += 1;
            }
        }

        // 2. Run inverses of cells that point INTO target.
        let mut dependents: Vec<String> = self
            .cells
            .iter()
            .filter(|(name, cell)| *name != target && cell.links.contains(target))
            .map(|(name, _)| name.clone())
            .collect();
        dependents.sort();

        for dep in &dependents {
            if let Some(cell) = self.cells.get(dep) {
                if let Some(inv) = &cell.effect_inverse {
                    self.inverses_run.push((dep.clone(), inv.clone()));
                    n += 1;
                }
            }
        }

        // 3. Remove the target, its root mark and every link to or from it.
        self.cells.remove(target);
        self.roots.remove(target);
        for cell in self.cells.values_mut() {
            cell.links.remove(target);
            cell.linked_from.remove(target);
        }
        n
    }

    /// Number of live cells.
    pub fn live_count(&self) -> usize {
        self.cells.len()
    }

    /// Number of root cells.
    pub fn root_count(&self) -> usize {
        self.roots.len()
    }

    /// Total number of inverses recorded across all collections.
    pub fn inverse_count(&self) -> usize {
        self.inverses_run.len()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_allocates() {
        let mut gc = Gc::new();
        gc.bind("a", Some("1"), false);
        assert_eq!(gc.live_count(), 1);
        assert_eq!(gc.root_count(), 0);
    }

    #[test]
    fn bind_root() {
        let mut gc = Gc::new();
        gc.bind("a", Some("1"), true);
        assert_eq!(gc.root_count(), 1);
    }

    #[test]
    fn link_updates_reachability() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("child", None, false);
        gc.link("root", "child");
        let reachable = gc.reachable("root");
        assert!(reachable.contains("child"));
        assert!(reachable.contains("root"));
    }

    #[test]
    fn collect_removes_unreachable() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("orphan", None, false);
        let collected = gc.collect();
        assert_eq!(collected, 1);
        assert_eq!(gc.live_count(), 1);
    }

    #[test]
    fn collect_keeps_reachable() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("child", Some("data"), false);
        gc.link("root", "child");
        let collected = gc.collect();
        assert_eq!(collected, 0);
        assert_eq!(gc.live_count(), 2);
    }

    #[test]
    fn viewed_cells_survive() {
        let mut gc = Gc::new();
        gc.bind("orphan", Some("data"), false);
        gc.view("orphan", "someone"); // read barrier
        let collected = gc.collect();
        assert_eq!(collected, 0);
        assert_eq!(gc.live_count(), 1);
    }

    #[test]
    fn tick_triggers_collection() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("orphan1", None, false);
        gc.bind("orphan2", None, false);
        let n = gc.tick();
        assert_eq!(n, 2);
        assert_eq!(gc.tick_count, 1);
        assert_eq!(gc.collections, 1);
    }

    #[test]
    fn effect_inverse_logged_on_collect() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("resource", None, false);
        gc.effect("resource", "cleanup");
        let collected = gc.collect();
        assert_eq!(collected, 1);
        assert_eq!(gc.inverses_run.len(), 1);
        assert_eq!(
            gc.inverses_run[0],
            ("resource".to_string(), "cleanup".to_string())
        );
    }

    #[test]
    fn drop_runs_dependent_inverses() {
        let mut gc = Gc::new();
        gc.bind("root", None, true);
        gc.bind("target", None, false);
        gc.effect("target", "cleanup_target");
        gc.effect("root", "cleanup_root");
        gc.link("root", "target");

        let n = gc.drop_cell("target");
        // root's inverse runs because it links INTO target
        assert_eq!(n, 2);
        assert!(gc
            .inverses_run
            .iter()
            .any(|(c, i)| c == "target" && i == "cleanup_target"));
        assert!(gc
            .inverses_run
            .iter()
            .any(|(c, i)| c == "root" && i == "cleanup_root"));
        assert_eq!(gc.live_count(), 1);
    }

    #[test]
    fn transitive_reachability() {
        let mut gc = Gc::new();
        gc.bind("a", None, true);
        gc.bind("b", None, false);
        gc.bind("c", None, false);
        gc.bind("d", None, false);
        gc.link("a", "b");
        gc.link("b", "c");
        // d is not linked from anything reachable
        let collected = gc.collect();
        assert_eq!(collected, 1); // only d dies
        assert_eq!(gc.live_count(), 3);
    }

    #[test]
    fn multiple_roots() {
        let mut gc = Gc::new();
        gc.bind("r1", None, true);
        gc.bind("r2", None, true);
        gc.bind("child1", None, false);
        gc.bind("child2", None, false);
        gc.bind("orphan", None, false);
        gc.link("r1", "child1");
        gc.link("r2", "child2");
        let collected = gc.collect();
        assert_eq!(collected, 1); // orphan only
        assert_eq!(gc.live_count(), 4);
    }

    #[test]
    fn view_returns_value() {
        let mut gc = Gc::new();
        gc.bind("a", Some("hello"), false);
        assert_eq!(gc.view("a", "viewer"), Some("hello"));
        assert_eq!(gc.cells["a"].view_history, vec!["viewer".to_string()]);
    }

    #[test]
    fn view_missing_returns_none() {
        let mut gc = Gc::new();
        assert_eq!(gc.view("ghost", "nobody"), None);
    }
}
