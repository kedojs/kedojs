# Panic Boundary Audit

Status date: 2026-06-06

This audit tracks the current raw panic-site inventory for KedoJS release
surfaces. It is a lexical audit, not proof that every error path has linked
runtime coverage.

## Scope

The current sweep covers Rust sources under:

- `packages/`
- `cli/`
- `kedo_js/`
- `bundler/`

The audit target is code reachable from native callbacks, host operations,
module loader hooks, timer/job processing, async completion paths, CLI runtime
setup, std bundling, and std-builder execution. Unit tests, benches, and
rustdoc examples are not release paths. Raw ad-hoc sweeps may still find inline
test modules; `make audit-phase01` filters them for the release gate.

## Search

```bash
rg -n "unwrap\(|expect\(|panic!|todo!|unreachable!|assert!\(" \
  kedojs/packages kedojs/cli kedojs/kedo_js kedojs/bundler \
  -g "*.rs" -g "!**/tests/**" -g "!**/benches/**"
```

The repeatable gate is:

```bash
make audit-phase01
```

As of this audit, every remaining hit from that command is classified as one of:

- `#[cfg(test)]` unit-test assertions or setup in `cli/std_loader.rs`,
  `cli/testing/scanner.rs`, `packages/kedo_core/job.rs`,
  `packages/kedo_core/modules.rs`, `packages/kedo_std/timer_queue.rs`,
  `packages/kedo_std/buffer_channel.rs`, `packages/kedo_std/net/tcp.rs`,
  `packages/kedo_std/http/{request,response,decoder,encoder,fetch,http_server,utils}.rs`,
  and `packages/kedo_web/signals.rs`.
- Rustdoc example snippets in `packages/kedo_std/buffer_channel.rs`.

No current hit from the scanned Rust release surfaces is classified as a live
callback, host op, module-loader, timer/job, async-completion, bundler, or CLI
runtime-init panic boundary.

## Completed Cleanup

The cleanup that feeds this audit moved these surfaces onto fallible behavior:

- Runtime creation and CLI/test-runner setup now report errors instead of
  unwrapping.
- Module loader callbacks no longer use raw `unwrap` or `unreachable!` paths.
- Console, timer, filesystem, stream, fetch, HTTP, URL, encoding, signal, and
  runtime callbacks use rust-jsc typed callback signatures with fallible
  `JSResult` returns where JavaScript exceptions are needed.
- Timer queue polling, simple job queue future-job handling, HTTP request/body
  conversion, buffer-channel async writes, and bundler/std-builder operations
  no longer use raw panic macros for normal failure paths.
- Stale commented blocks with panic-heavy examples were removed from the URL and
  filesystem surfaces.

## Remaining Risk

This audit does not close the release gate by itself. Remaining work:

- Add linked JavaScriptCore tests that prove callback conversion failures,
  missing state, module-load errors, timer/job failures, stream/fetch/body
  failures, and async cancellation paths become JavaScript exceptions or promise
  rejections instead of process panics.
- Keep reviewing semantic error paths in fetch, HTTP, file, URL, and header code
  where a failure can be reported incorrectly even without a literal panic site.
- Re-run the sweep when new native callbacks, host operations, or async resource
  guards are added.
