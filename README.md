# quilt-cycle

Garbage collector where the 5 Quilt opcodes ARE the GC boundary.

Layer 5 of the [Quilt polyformalism](https://github.com/SuperInstance/quilt-core):
the 5 opcodes materialize as the garbage collection boundary.

| Opcode | GC role |
|--------|---------|
| BIND   | Allocates a cell |
| LINK   | Updates the reachability graph |
| EFFECT | Runs its inverse on collect |
| VIEW   | Is a read barrier |
| TICK   | Triggers the collector |

## The insight

Reachability is not a runtime implementation detail. It IS the link graph.
The same LINK that declares a dependency declares a reference. Collecting
unreachable cells is traversing the link graph from roots — nothing more.

## Usage

```rust
use quilt_cycle::Gc;

let mut gc = Gc::new();
gc.bind("root_cell", Some("alive"), true);
gc.bind("child", Some("also alive"), false);
gc.bind("orphan", Some("gonna die"), false);
gc.link("root_cell", "child");

let collected = gc.tick();
assert_eq!(collected, 1); // orphan collected
```

## License

MIT
