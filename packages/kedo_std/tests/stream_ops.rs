/// Integration tests for stream channel operations.
///
/// These tests validate the full lifecycle of BoundedBufferChannel and
/// UnboundedBufferChannel — the Rust primitives that back kedo_web's
/// ReadableStream and WritableStream JS classes.
///
/// Coverage:
/// - Channel creation and capacity
/// - Read/write lifecycle (sync and async)
/// - Backpressure (bounded full → ChannelFull)
/// - Close semantics (close → reads drain → Closed)
/// - StreamCompletion future resolution
/// - Reader acquisition (take-once semantics)
/// - Stream trait (poll_next) integration
/// - Multi-chunk throughput
use kedo_std::{
    BoundedBufferChannel, BufferChannel, BufferChannelReader, BufferChannelWriter,
    StreamError, UnboundedBufferChannel,
};

// ========================= Bounded Channel Tests =========================

#[tokio::test]
async fn bounded_write_then_read() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let mut reader = channel.acquire_reader().unwrap();
    let writer = channel.acquire_writer().unwrap();

    let data = vec![1u8, 2, 3, 4];
    writer.try_write(data.clone()).unwrap();

    let result = reader.try_read().unwrap();
    assert_eq!(result, data);
}

#[tokio::test]
async fn bounded_async_write_then_read() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let writer = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    let data = vec![10u8, 20, 30];
    writer.write(data.clone()).await.unwrap();

    let result = reader.read().await.unwrap();
    assert_eq!(result, data);
}

#[tokio::test]
async fn bounded_try_read_empty_returns_empty() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let mut reader = channel.acquire_reader().unwrap();

    let result = reader.try_read();
    assert_eq!(result, Err(StreamError::Empty));
}

#[tokio::test]
async fn bounded_backpressure_channel_full() {
    // Capacity 1 — second write should fail with ChannelFull
    let channel = BoundedBufferChannel::<Vec<u8>>::new(1);
    let writer = channel.writer().unwrap();

    writer.try_write(vec![1]).unwrap();
    let result = writer.try_write(vec![2]);
    assert_eq!(result, Err(StreamError::ChannelFull));
}

#[tokio::test]
async fn bounded_close_then_write_returns_closed() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let writer = channel.acquire_writer().unwrap();

    channel.close();

    let result = writer.try_write(vec![1]);
    assert_eq!(result, Err(StreamError::Closed));
}

#[tokio::test]
async fn bounded_close_drains_remaining() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let mut reader = channel.acquire_reader().unwrap();
    let writer = channel.acquire_writer().unwrap();

    // Write then close — reader should still get buffered data
    writer.try_write(vec![1, 2]).unwrap();
    writer.try_write(vec![3, 4]).unwrap();
    drop(writer);
    channel.close();

    let first = reader.try_read().unwrap();
    assert_eq!(first, vec![1, 2]);
    let second = reader.try_read().unwrap();
    assert_eq!(second, vec![3, 4]);
    // Now drained — should get Closed
    let result = reader.try_read();
    assert!(result.is_err());
}

#[tokio::test]
async fn bounded_completion_resolves_on_close() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let mut completion = channel.completion();

    // Close should resolve the completion future immediately
    channel.close();

    // Since completion is Rc-based (!Send), await it inline
    let result = (&mut completion).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn bounded_reader_take_once() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);

    let reader1 = channel.acquire_reader();
    assert!(reader1.is_some());

    // Second acquire should return None (reader already taken)
    let reader2 = channel.acquire_reader();
    assert!(reader2.is_none());
}

#[tokio::test]
async fn bounded_multi_chunk_throughput() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(1024);
    let writer = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    let chunk_count = 100;
    let chunk_size = 1024;

    // Write all chunks
    for i in 0..chunk_count {
        let chunk = vec![i as u8; chunk_size];
        writer.write(chunk).await.unwrap();
    }

    // Read all chunks
    for i in 0..chunk_count {
        let result = reader.read().await.unwrap();
        assert_eq!(result.len(), chunk_size);
        assert_eq!(result[0], i as u8);
    }
}

#[tokio::test]
async fn bounded_poll_next_stream() {
    use futures::StreamExt;

    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let mut reader = channel.acquire_reader().unwrap();
    let writer = channel.acquire_writer().unwrap();

    writer.try_write(vec![1]).unwrap();
    writer.try_write(vec![2]).unwrap();
    writer.try_write(vec![3]).unwrap();
    // Drop sender to signal end of stream
    drop(writer);
    channel.close();

    let mut collected = vec![];
    while let Some(item) = reader.next().await {
        collected.push(item);
    }
    assert_eq!(collected, vec![vec![1], vec![2], vec![3]]);
}

// ========================= Unbounded Channel Tests =========================

#[tokio::test]
async fn unbounded_write_then_read() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let mut reader = channel.acquire_reader().unwrap();
    let writer = channel.acquire_writer().unwrap();

    let data = vec![42u8, 43, 44];
    writer.try_write(data.clone()).unwrap();

    let result = reader.try_read().unwrap();
    assert_eq!(result, data);
}

#[tokio::test]
async fn unbounded_async_write_then_read() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let writer = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    // Unbounded doesn't support async write — use try_write
    writer.try_write(vec![5, 6, 7]).unwrap();
    let result = reader.read().await.unwrap();
    assert_eq!(result, vec![5, 6, 7]);
}

#[tokio::test]
async fn unbounded_no_backpressure() {
    // Unbounded channels should accept unlimited writes
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let writer = channel.acquire_writer().unwrap();

    for i in 0..1000u16 {
        writer.try_write(vec![i as u8]).unwrap();
    }
}

#[tokio::test]
async fn unbounded_close_then_write_returns_closed() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let writer = channel.acquire_writer().unwrap();

    channel.close();

    let result = writer.try_write(vec![1]);
    assert_eq!(result, Err(StreamError::Closed));
}

#[tokio::test]
async fn unbounded_completion_resolves_on_close() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let mut completion = channel.completion();

    channel.close();

    let result = (&mut completion).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn unbounded_reader_take_once() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();

    let reader1 = channel.acquire_reader();
    assert!(reader1.is_some());

    let reader2 = channel.acquire_reader();
    assert!(reader2.is_none());
}

#[tokio::test]
async fn unbounded_poll_next_stream() {
    use futures::StreamExt;

    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let mut reader = channel.acquire_reader().unwrap();
    let writer = channel.acquire_writer().unwrap();

    writer.try_write(vec![10]).unwrap();
    writer.try_write(vec![20]).unwrap();
    writer.try_write(vec![30]).unwrap();

    drop(writer);
    channel.close();

    let mut collected = vec![];
    while let Some(item) = reader.next().await {
        collected.push(item);
    }
    assert_eq!(collected, vec![vec![10], vec![20], vec![30]]);
}

// ========================= Concurrent Read/Write Tests =========================

#[tokio::test]
async fn bounded_concurrent_producer_consumer() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(16);
    let writer = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    let count = 50;

    let producer = tokio::spawn(async move {
        for i in 0..count {
            writer.write(vec![i as u8]).await.unwrap();
        }
    });

    let consumer = tokio::spawn(async move {
        let mut received = vec![];
        for _ in 0..count {
            let item = reader.read().await.unwrap();
            received.push(item[0]);
        }
        received
    });

    producer.await.unwrap();
    let received = consumer.await.unwrap();
    assert_eq!(received.len(), count);
    // Values may arrive in order (single producer, single consumer)
    for (i, val) in received.iter().enumerate() {
        assert_eq!(*val, i as u8);
    }
}

#[tokio::test]
async fn unbounded_concurrent_producer_consumer() {
    let mut channel = UnboundedBufferChannel::<Vec<u8>>::new();
    let writer = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    let count = 100;

    // Unbounded doesn't support async write — use try_write in producer
    let producer = tokio::spawn(async move {
        for i in 0..count {
            writer.try_write(vec![i as u8]).unwrap();
        }
    });

    let consumer = tokio::spawn(async move {
        let mut received = vec![];
        for _ in 0..count {
            let item = reader.read().await.unwrap();
            received.push(item[0]);
        }
        received
    });

    producer.await.unwrap();
    let received = consumer.await.unwrap();
    assert_eq!(received.len(), count);
}

// ========================= Writer Clone Tests =========================

#[tokio::test]
async fn bounded_writer_clone_independent() {
    let mut channel = BoundedBufferChannel::<Vec<u8>>::new(64);
    let writer1 = channel.acquire_writer().unwrap();
    let writer2 = channel.acquire_writer().unwrap();
    let mut reader = channel.acquire_reader().unwrap();

    writer1.try_write(vec![1]).unwrap();
    writer2.try_write(vec![2]).unwrap();

    let a = reader.try_read().unwrap();
    let b = reader.try_read().unwrap();
    assert_eq!(a, vec![1]);
    assert_eq!(b, vec![2]);
}
