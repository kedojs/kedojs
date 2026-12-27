use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use std::any::TypeId;

// Dummy types to simulate the 13 classes registered at startup.
// We need distinct TypeIds, so each struct is unique.
struct T0;
struct T1;
struct T2;
struct T3;
struct T4;
struct T5;
struct T6;
struct T7;
struct T8;
struct T9;
struct T10;
struct T11;
struct T12;
struct T13;
struct T14;
struct T15;

/// Benchmark: ClassTable::get lookup with FxHashMap<TypeId, JSClass>.
///
/// WHY: ClassTable::get is called on every JS→Rust callback that needs
/// to create a JS object from a Rust struct. It's one of the most
/// frequently called functions in the runtime. The FxHashMap + TypeId
/// combination should give near-O(1) lookup. This benchmark verifies
/// that the lookup stays fast as the table grows.
///
/// WHAT WE EXPECT: ~5-15ns per lookup (FxHashMap identity hash on TypeId).
/// If this regresses, something is wrong with the hash function or
/// the table is being rebuilt.
fn bench_class_table_get(c: &mut Criterion) {
    let mut group = c.benchmark_group("class_table_get");

    // We can't create real JSClass without a JSContext, so we benchmark
    // the HashMap operations directly using TypeId as the key.
    // This isolates the hash+lookup cost.

    for count in [4, 8, 13, 20] {
        group.bench_with_input(BenchmarkId::new("lookup", count), &count, |b, &count| {
            use rustc_hash::FxHashMap;

            let mut map = FxHashMap::with_capacity_and_hasher(64, Default::default());

            // Insert `count` entries with distinct TypeIds
            let type_ids: Vec<TypeId> = vec![
                TypeId::of::<T0>(),
                TypeId::of::<T1>(),
                TypeId::of::<T2>(),
                TypeId::of::<T3>(),
                TypeId::of::<T4>(),
                TypeId::of::<T5>(),
                TypeId::of::<T6>(),
                TypeId::of::<T7>(),
                TypeId::of::<T8>(),
                TypeId::of::<T9>(),
                TypeId::of::<T10>(),
                TypeId::of::<T11>(),
                TypeId::of::<T12>(),
                TypeId::of::<T13>(),
                TypeId::of::<T14>(),
                TypeId::of::<T15>(),
            ];

            for (i, type_id) in
                type_ids.iter().enumerate().take(count.min(type_ids.len()))
            {
                map.insert(*type_id, i);
            }

            // Benchmark looking up an existing key
            let target = type_ids[0];
            b.iter(|| {
                black_box(map.get(&target));
            });
        });
    }

    group.finish();
}

/// Benchmark: ClassTable::insert.
///
/// WHY: Called 13 times at startup. Not a hot path, but we want to
/// ensure the pre-allocated capacity (64) prevents rehashing.
fn bench_class_table_insert(c: &mut Criterion) {
    use rustc_hash::FxHashMap;

    c.bench_function("class_table_insert_13", |b| {
        let type_ids: Vec<TypeId> = vec![
            TypeId::of::<T0>(),
            TypeId::of::<T1>(),
            TypeId::of::<T2>(),
            TypeId::of::<T3>(),
            TypeId::of::<T4>(),
            TypeId::of::<T5>(),
            TypeId::of::<T6>(),
            TypeId::of::<T7>(),
            TypeId::of::<T8>(),
            TypeId::of::<T9>(),
            TypeId::of::<T10>(),
            TypeId::of::<T11>(),
            TypeId::of::<T12>(),
        ];

        b.iter(|| {
            let mut map: FxHashMap<TypeId, usize> =
                FxHashMap::with_capacity_and_hasher(64, Default::default());
            for (i, tid) in type_ids.iter().enumerate() {
                map.insert(*tid, i);
            }
            black_box(&map);
        });
    });
}

/// Benchmark: ClassTable::contains check.
///
/// WHY: Contains is used for guard checks. Should be same cost
/// as get (just without the value return). Verifying.
fn bench_class_table_contains(c: &mut Criterion) {
    use rustc_hash::FxHashMap;

    let mut map = FxHashMap::with_capacity_and_hasher(64, Default::default());
    let type_ids: Vec<TypeId> = vec![
        TypeId::of::<T0>(),
        TypeId::of::<T1>(),
        TypeId::of::<T2>(),
        TypeId::of::<T3>(),
        TypeId::of::<T4>(),
        TypeId::of::<T5>(),
        TypeId::of::<T6>(),
        TypeId::of::<T7>(),
        TypeId::of::<T8>(),
        TypeId::of::<T9>(),
        TypeId::of::<T10>(),
        TypeId::of::<T11>(),
        TypeId::of::<T12>(),
    ];
    for (i, tid) in type_ids.iter().enumerate() {
        map.insert(*tid, i);
    }

    c.bench_function("class_table_contains_hit", |b| {
        let target = TypeId::of::<T5>();
        b.iter(|| {
            black_box(map.contains_key(&target));
        });
    });

    c.bench_function("class_table_contains_miss", |b| {
        let target = TypeId::of::<T15>(); // Not inserted
        b.iter(|| {
            black_box(map.contains_key(&target));
        });
    });
}

criterion_group!(
    benches,
    bench_class_table_get,
    bench_class_table_insert,
    bench_class_table_contains,
);
criterion_main!(benches);
