use quilt_cycle::Gc;
use std::collections::BTreeSet;

#[test]
fn a_viewed_cell_keeps_what_it_links_to() {
    let mut gc = Gc::new();
    gc.link("p", "child");
    gc.view("p", "someone");
    assert_eq!(gc.tick(), 0);
    assert!(gc.cells.contains_key("child"));
}

#[test]
fn collected_cells_leave_no_back_links() {
    let mut gc = Gc::new();
    gc.bind("root", None, true);
    gc.link("orphan", "root");
    gc.tick();
    assert!(gc.cells["root"].linked_from.is_empty());
}

#[test]
fn a_dropped_cell_leaves_no_links_or_root_mark() {
    let mut gc = Gc::new();
    gc.bind("keep", None, true);
    gc.bind("gone", None, true);
    gc.link("keep", "gone");
    gc.link("gone", "keep");
    gc.drop_cell("gone");
    assert!(gc.cells["keep"].links.is_empty());
    assert!(gc.cells["keep"].linked_from.is_empty());
    assert_eq!(gc.root_count(), 1);
}

#[test]
fn binding_again_keeps_links_and_inverse() {
    let mut gc = Gc::new();
    gc.bind("root", None, true);
    gc.link("root", "a");
    gc.link("a", "b");
    gc.effect("a", "undo");
    gc.bind("a", Some("new value"), false);
    assert_eq!(gc.tick(), 0);
    assert_eq!(gc.cells["a"].effect_inverse.as_deref(), Some("undo"));
    assert_eq!(gc.cells["a"].value.as_deref(), Some("new value"));
}

#[test]
fn inverses_are_logged_in_name_order() {
    let mut gc = Gc::new();
    for i in (0..20).rev() {
        gc.effect(&format!("c{i:02}"), "undo");
    }
    gc.tick();
    let names: Vec<_> = gc.inverses_run.iter().map(|(c, _)| c.clone()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}

#[test]
fn collection_matches_a_slow_fixed_point_on_random_graphs() {
    let mut seed = 11u64;
    let mut next = move |m: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((seed >> 33) % m) as usize
    };
    for _ in 0..3000 {
        let n = next(9) + 1;
        let mut gc = Gc::new();
        let mut alive = BTreeSet::new();
        for i in 0..n {
            let root = next(4) == 0;
            gc.bind(&i.to_string(), None, root);
            if root {
                alive.insert(i.to_string());
            }
        }
        let edges: Vec<(usize, usize)> = (0..next(15))
            .map(|_| (next(n as u64), next(n as u64)))
            .collect();
        for (a, b) in &edges {
            gc.link(&a.to_string(), &b.to_string());
        }
        for i in 0..n {
            if next(6) == 0 {
                gc.view(&i.to_string(), "v");
                alive.insert(i.to_string());
            }
        }
        // Slow way: follow every edge until nothing changes.
        for _ in 0..n {
            for (a, b) in &edges {
                if alive.contains(&a.to_string()) {
                    alive.insert(b.to_string());
                }
            }
        }
        gc.tick();
        let got: BTreeSet<String> = gc.cells.keys().cloned().collect();
        assert_eq!(got, alive, "edges {edges:?}");
    }
}
