use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use kedo_std::{
    BoundedBufferChannel, BufferChannel, BufferChannelReader, BufferChannelWriter,
    UnboundedBufferChannel,
};
use tokio::runtime::Runtime;

/// Benchmark: BoundedBufferChannel synchronous write + try_read cycle.
///
/// WHY: Every ReadableStream chunk flows through a BoundedBufferChannel.
/// This measures the raw channel throughput without async overhead.
/// The write→try_read path is the tightest inner loop in stream processing.
fn bench_bounded_channel_sync(c: &mut Criterion) {
    let mut group = c.benchmark_group("bounded_channel_sync");

    for size in [64, 256, 1024, 4096] {
        group.bench_with_input(
            BenchmarkId::new("write_read", size),
            &size,
            |b, &size| {
                let rt = Runtime::new().unwrap();
                b.iter(|| {
                    rt.block_on(async {
                        let mut channel = BoundedBufferChannel::<Vec<u8>>::new(128);
                        let writer = channel.acquire_writer().unwrap();
                        let mut reader = channel.acquire_reader().unwrap();
                        for _ in 0..100 {
                            writer.write(black_box(vec![0u8; size])).await.unwrap();
                            let _ = black_box(reader.try_read());
                        }
                    })
                });
            },
        );
    }

    group.finish();
}

/// Benchmark: BoundedBufferChannel async write + async read cycle.
///
/// WHY: The async path (read().await) includes waker registration and
/// context switching overhead. This is the real-world hot path when
/// JS awaits reader.read().
fn bench_bounded_channel_async(c: &mut Criterion) {
    let mut group = c.benchmark_group("bounded_channel_async");

    for size in [64, 1024, 4096] {
        group.bench_with_input(
            BenchmarkId::new("write_read", size),
            &size,
            |b, &size| {
                let rt = Runtime::new().unwrap();
                b.iter(|| {
                    rt.block_on(async {
                        let mut channel = BoundedBufferChannel::<Vec<u8>>::new(128);
                        let writer = channel.acquire_writer().unwrap();
                        let mut reader = channel.acquire_reader().unwrap();
                        for _ in 0..100 {
                            writer.write(black_box(vec![0u8; size])).await.unwrap();
                            let _ = black_box(reader.read().await);
                        }
                    })
                });
            },
        );
    }

    group.finish();
}

/// Benchmark: UnboundedBufferChannel write + read cycle.
///
/// WHY: The HTTP server dispatches request events through an unbounded
/// channel. This measures the throughput of the event dispatch path.
/// Note: UnboundedBufferChannelWriter only supports try_write (not async write).
fn bench_unbounded_channel(c: &mut Criterion) {
    let mut group = c.benchmark_group("unbounded_channel");

    for size in [64, 1024, 4096] {
        group.bench_with_input(
            BenchmarkId::new("write_read", size),
            &size,
            |b, &size| {
                b.iter(|| {
                    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
                    let writer = channel.acquire_writer().unwrap();
                    let mut reader = channel.acquire_reader().unwrap();
                    for _ in 0..100 {
                        writer.try_write(black_box(vec![0u8; size])).unwrap();
                        let _ = black_box(reader.try_read());
                    }
                });
            },
        );
    }

    group.finish();
}

/// Benchmark: Channel close detection overhead.
///
/// WHY: The `closed` AtomicBool is checked on every write via try_write.
/// This measures whether the Ordering::Relaxed load is showing up
/// in the critical path (it shouldn't — this should be ~0 cost).
/// Uses try_write (non-blocking) to avoid deadlocking on a full channel.
fn bench_channel_close_check(c: &mut Criterion) {
    c.bench_function("bounded_close_check_trywrite", |b| {
        b.iter(|| {
            let mut channel = BoundedBufferChannel::<Vec<u8>>::new(1024);
            let writer = channel.acquire_writer().unwrap();
            let mut reader = channel.acquire_reader().unwrap();
            // Write 1000 items, each triggers closed.load(Relaxed) guard
            for _ in 0..1000 {
                writer.try_write(black_box(vec![0u8; 64])).unwrap();
                let _ = black_box(reader.try_read());
            }
        });
    });

    c.bench_function("unbounded_close_check_trywrite", |b| {
        b.iter(|| {
            let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
            let writer = channel.acquire_writer().unwrap();
            let mut reader = channel.acquire_reader().unwrap();
            for _ in 0..1000 {
                writer.try_write(black_box(vec![0u8; 64])).unwrap();
                let _ = black_box(reader.try_read());
            }
        });
    });

    // Measure write-after-close (the fast-reject path)
    c.bench_function("bounded_write_after_close", |b| {
        b.iter(|| {
            let mut channel = BoundedBufferChannel::<Vec<u8>>::new(128);
            let writer = channel.acquire_writer().unwrap();
            channel.close();
            for _ in 0..1000 {
                let _ = black_box(writer.try_write(vec![0u8; 64]));
            }
        });
    });
}

/// Benchmark: Channel creation overhead.
///
/// WHY: Each ReadableStream creates a new channel. If channel
/// construction is expensive (allocations, Arc creation), it
/// shows up in stream-heavy workloads.
fn bench_channel_creation(c: &mut Criterion) {
    c.bench_function("bounded_channel_create", |b| {
        b.iter(|| {
            black_box(BoundedBufferChannel::<Vec<u8>>::new(128));
        });
    });

    c.bench_function("unbounded_channel_create", |b| {
        b.iter(|| {
            black_box(UnboundedBufferChannel::<Vec<u8>>::new());
        });
    });
}

criterion_group!(
    benches,
    bench_bounded_channel_sync,
    bench_bounded_channel_async,
    bench_unbounded_channel,
    bench_channel_close_check,
    bench_channel_creation,
);
criterion_main!(benches);
