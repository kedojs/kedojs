#!/usr/bin/env python3
"""Small dependency-free HTTP load driver for KedoJS server benchmarks."""

from __future__ import annotations

import argparse
import http.client
import json
import math
import statistics
import sys
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable
from urllib.parse import urlparse


@dataclass(frozen=True)
class WorkerResult:
    latencies_ms: list[float]
    bytes_read: int
    status_sum: int
    errors: list[str]


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run a fixed HTTP request workload and emit JSON metrics.",
    )
    parser.add_argument("--url", required=True, help="HTTP URL to benchmark")
    parser.add_argument(
        "--requests",
        type=int,
        default=1000,
        help="Total requests to send. Default: 1000",
    )
    parser.add_argument(
        "--concurrency",
        type=int,
        default=16,
        help="Concurrent worker connections. Default: 16",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=10.0,
        help="Socket timeout in seconds. Default: 10",
    )
    parser.add_argument(
        "--output",
        help="Optional JSON output path for benchmark artifacts.",
    )
    return parser.parse_args()


def percentile(sorted_values: list[float], percentile_value: float) -> float:
    if not sorted_values:
        return 0.0

    index = math.ceil((percentile_value / 100.0) * len(sorted_values)) - 1
    index = max(0, min(index, len(sorted_values) - 1))
    return sorted_values[index]


def request_counts(total_requests: int, concurrency: int) -> Iterable[int]:
    base, remainder = divmod(total_requests, concurrency)
    for worker_index in range(concurrency):
        yield base + (1 if worker_index < remainder else 0)


def connect(parsed_url, timeout: float) -> http.client.HTTPConnection:
    if parsed_url.scheme != "http":
        raise ValueError("http_load.py only supports http:// URLs")

    port = parsed_url.port or 80
    return http.client.HTTPConnection(
        parsed_url.hostname,
        port=port,
        timeout=timeout,
    )


def run_worker(parsed_url, count: int, timeout: float) -> WorkerResult:
    path = parsed_url.path or "/"
    if parsed_url.query:
        path = f"{path}?{parsed_url.query}"

    latencies_ms: list[float] = []
    bytes_read = 0
    status_sum = 0
    errors: list[str] = []
    connection: http.client.HTTPConnection | None = None

    for _ in range(count):
        started_ns = time.perf_counter_ns()
        try:
            if connection is None:
                connection = connect(parsed_url, timeout)

            connection.request("GET", path)
            response = connection.getresponse()
            body = response.read()
            elapsed_ns = time.perf_counter_ns() - started_ns
            latencies_ms.append(elapsed_ns / 1_000_000.0)
            status_sum += response.status
            bytes_read += len(body)

            if response.status != 200:
                errors.append(f"status={response.status}")
        except Exception as error:  # noqa: BLE001 - artifact must capture any client failure.
            errors.append(str(error))
            if connection is not None:
                connection.close()
                connection = None

    if connection is not None:
        connection.close()

    return WorkerResult(latencies_ms, bytes_read, status_sum, errors)


def main() -> int:
    args = parse_args()
    if args.requests <= 0:
        print("--requests must be positive", file=sys.stderr)
        return 2
    if args.concurrency <= 0:
        print("--concurrency must be positive", file=sys.stderr)
        return 2
    if args.concurrency > args.requests:
        args.concurrency = args.requests

    parsed_url = urlparse(args.url)
    started = time.perf_counter()
    results: list[WorkerResult] = []

    with ThreadPoolExecutor(max_workers=args.concurrency) as executor:
        futures = [
            executor.submit(run_worker, parsed_url, count, args.timeout)
            for count in request_counts(args.requests, args.concurrency)
            if count > 0
        ]

        for future in as_completed(futures):
            results.append(future.result())

    elapsed_s = time.perf_counter() - started
    latencies_ms = [
        latency
        for result in results
        for latency in result.latencies_ms
    ]
    latencies_ms.sort()
    errors = [error for result in results for error in result.errors]
    completed = len(latencies_ms)
    throughput = completed / elapsed_s if elapsed_s > 0 else 0.0

    artifact = {
        "url": args.url,
        "requests": args.requests,
        "completed": completed,
        "concurrency": args.concurrency,
        "elapsed_seconds": elapsed_s,
        "requests_per_second": throughput,
        "latency_ms": {
            "min": latencies_ms[0] if latencies_ms else 0.0,
            "mean": statistics.fmean(latencies_ms) if latencies_ms else 0.0,
            "p50": percentile(latencies_ms, 50.0),
            "p95": percentile(latencies_ms, 95.0),
            "p99": percentile(latencies_ms, 99.0),
            "max": latencies_ms[-1] if latencies_ms else 0.0,
        },
        "bytes_read": sum(result.bytes_read for result in results),
        "status_sum": sum(result.status_sum for result in results),
        "errors": errors[:20],
        "error_count": len(errors),
    }

    if args.output:
        output_path = Path(args.output)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(json.dumps(artifact, indent=2) + "\n", encoding="utf-8")

    print(
        "http-load "
        f"completed={completed}/{args.requests} "
        f"rps={throughput:.2f} "
        f"p50={artifact['latency_ms']['p50']:.3f}ms "
        f"p95={artifact['latency_ms']['p95']:.3f}ms "
        f"p99={artifact['latency_ms']['p99']:.3f}ms "
        f"errors={len(errors)}"
    )

    if completed != args.requests or errors:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
