# KedoJS API Status Ledger

Status date: 2026-06-06. This is the Phase 0 conformance ledger for the
currently exposed KedoJS surface. It is deliberately conservative: no API is
marked stable until linked runtime tests and the relevant WPT/local ledgers
prove the behavior.

## Status Vocabulary

| Status | Meaning |
| --- | --- |
| Stable | Public for 0.5.0 with runtime tests, type coverage, docs, and conformance evidence. |
| Partial | Exposed and useful, but missing conformance, lifecycle, security, type, or edge-case evidence. |
| Experimental | Exposed or available for internal use, but not part of the stable 0.5.0 contract. |
| Deferred | Planned or desired, but not exposed as stable in 0.5.0. |
| Blocked | Cannot be validated or completed until an external blocker is removed. |

Current release rule: all exposed web APIs are **Partial** until the linked
JavaScriptCore runtime can execute the WPT smoke set and targeted follow-up
fixtures.

The current offline WPT smoke ledger is `tests/wpt/SMOKE_LEDGER.md`. It tracks
seven linked-run acceptance targets across Streams constructor/default-reader
behavior and Fetch Headers/Request/Response static APIs.

## Global Web Surface

| API | Status | Evidence | Required before Stable |
| --- | --- | --- | --- |
| `fetch` | Partial | Exposed from `@kedo/web`; native client uses `hyper-rustls` native roots and redirect handling. | WPT fetch ledgers for request/response/body/abort/redirect/headers, TLS smoke tests, streaming body lifecycle tests. |
| `Headers` | Partial | Local tests exist under `tests/web/headers*`; implementation normalizes before duplicate lookup, lets `set()` add missing headers, allows empty values, preserves separate `Set-Cookie` values, and validates native header-list entries before converting them to `HeaderMap`. | Targeted `fetch/api/headers/` WPT pass/fail/skip ledger and forbidden-header policy decision. |
| `Request` | Partial | Exposed globally and locally tested; body handling exists; `credentials` is stored from `RequestInit`, validated against the supported enum, and reflected by the getter. Public declarations use the standard `credentials` option instead of stale `requestCredentials`. String input URLs with embedded credentials are rejected. `RequestInit.referrer` validates URL input and reflects `about:client` / empty referrer through the getter; `RequestInit.window` is typed and accepted only as `null`. `RequestInit.referrerPolicy` is enum-validated and reflected; `RequestInit.integrity` is stored and reflected. `RequestInit.redirect` is validated against the supported enum; `RequestInit.keepalive` is boolean-coerced and forwarded to native fetch; `RequestInit.mode` and `RequestInit.cache` are enum-validated, including the `only-if-cached` plus `same-origin` guard; `RequestInit.method` validates HTTP method tokens, rejects forbidden methods, preserves valid custom method casing, and gates `no-cors` to simple methods. `Request.clone()` supports null, byte-source, and default `ReadableStream` bodies with independent headers/body and locked-or-disturbed-body rejection; native request conversion validates redirect and keep-alive bridge fields instead of coercing them. | Body-state/duplex/credentials/cache/referrer WPT coverage, byte-stream tee, full stream tee cancellation/backpressure ledgers, and unsupported-mode docs. |
| `Response` | Partial | Exposed globally and locally tested; body mixin and static helpers exist. Body-derived `Content-Type` now updates the live `Headers` object and is synchronized into native HTTP conversion; constructor status validation rejects non-`200..=599` statuses including 101/103; `Response.redirect()` defaults to 302 and redirect/error headers are immutable; `Response.clone()` supports null, byte-source, and default `ReadableStream` bodies with independent headers/body, cloned typed-array chunks on the cloned stream branch, and locked-or-disturbed-body rejection; native response conversion validates status before `u16` conversion and Hyper status parsing. | URL/status metadata, null-body status, redirect WPT coverage, byte-stream tee, and full stream tee cancellation/backpressure ledgers. |
| `URL`, `URLSearchParams` | Partial | Backed by native `UrlRecord` parsing and local URL tests; `URL.protocol` normalizes a trailing `:` before native scheme updates, empty `URLSearchParams` updates clear the owning URL query, and `URL.host` assignment clears stale port state when no port is provided. | Focused `references/wpt/url/` ledger and remaining setter edge-case audit. |
| `TextDecoder` | Partial | Native encoding ops support labels, fatal mode, streaming decoder state, and BOM options. | Focused `references/wpt/encoding/` ledger for labels, streaming, fatal errors, BOM, and large inputs. |
| `TextEncoder` | Partial | `TextEncoder.encode()` now routes through the native `encoding_encode` op and returns `Uint8Array`. | Linked runtime test for UTF-8 output, large strings, replacement behavior, and removal of legacy `UFT8Encoding` assumptions from generated types. |
| `AbortController`, `AbortSignal` | Partial | Exposed globally and used by fetch/server paths. | WPT abort reason, timeout, any(), listener cleanup, fetch propagation, and stream propagation coverage. |
| `DOMException` | Partial | Exposed globally with name/message/code mapping. | Constructor, serialization, and WebIDL behavior coverage. |
| `ReadableStream` family | Partial | `ReadableStream`, default reader/controller, BYOB reader/request/controller, and queuing strategies are exported from `@kedo/stream`; `ReadableStream.prototype.tee()` now covers default streams and is used by Request/Response stream-body clone. | Streams Standard WPT ledgers for constructor, locking, cancel, async iteration, BYOB, byte-stream tee, pipeTo, pipeThrough, transfer decision, and backpressure. |
| `WritableStream` | Deferred | Not exported from the current std stream module. | Implementation, lifecycle tests, and WPT writable-streams ledger. |
| `TransformStream` | Deferred | Not exported from the current std stream module. | Implementation, backpressure tests, and WPT transform-streams ledger. |
| `WebSocket` | Deferred | No stable JavaScript API. | Client/server scope decision, implementation, and focused WPT/local tests. |
| `crypto`, `SubtleCrypto` | Deferred | No stable JavaScript API. | Security design, algorithm subset, native implementation, and WebCrypto ledgers. |
| `performance` | Deferred | No stable JavaScript API. | Timer source design and focused HR-time tests. |

## Kedo Namespace

| API | Status | Evidence | Required before Stable |
| --- | --- | --- | --- |
| `Kedo.serve` | Partial | Exposed from std web module; default bind is `127.0.0.1:8080`; explicit public bind requires `hostname`; explicit `port: 0` reaches the native layer for ephemeral binds; native port input is validated as an integer in `0..=65535`; `onListen.port` is typed and delivered as a number; PEM `key`/`cert` strings are wired to `tokio-rustls`, while the JS wrapper now rejects partial TLS fields, empty PEM strings, and unsupported `keyFormat` values before server startup. Public declarations include `onError` and allow sync or async handler/error responses; DER string TLS is no longer accepted by the declaration surface. The TypeScript declaration fixture covers `onListen.port` as numeric, handler/error response return types, and the PEM-only TLS shape, but local execution is pending `tsc`. `tests/security/server_security.test.js` covers loopback/public-bind defaults and JS-boundary TLS rejection for linked security smoke runs. | Returned server handle, close/ref/unref/address metadata, graceful drain, bounded queues, linked valid-PEM server TLS smoke tests, and a passing TypeScript declaration fixture gate. |
| `Kedo.readFileSync`, `Kedo.readFile` | Partial | Exposed by `@kedo/fs`; native ops return string content and report path errors as JS errors/callback errors. | Binary/typed-array read decision, permissions/default policy, path-context tests, linked lifecycle tests. |
| `Kedo.writeFileSync`, `Kedo.writeFile` | Partial | Exposed by `@kedo/fs`; string writes supported. | Binary write decision, overwrite/permission behavior, path-context tests, linked lifecycle tests. |
| `Kedo.readDirSync`, `Kedo.readDir`, `Kedo.DirEntry` | Partial | Directory entries expose name/type/symlink/parentPath fields. | Type declaration audit, symlink/platform behavior docs, linked tests. |
| `Kedo.removeSync`, `Kedo.remove` | Partial | Exposed by `@kedo/fs` with recursive option. | Permission/default policy, error semantics, recursive safety tests. |
| `Kedo.env`, `process.env`, child process | Deferred | Not exposed as stable std APIs. | Security model and explicit API design before exposure. |
| TCP/UDP/DNS/TLS JS APIs | Deferred | Rust TCP primitives exist in `kedo_std`, but no stable JavaScript API is exposed. | Permission model, lifecycle design, bounded queues, and local/WPT-style tests. |

## Standard Modules

| Module | Status | Current exports | Required before Stable |
| --- | --- | --- | --- |
| `@kedo/web` | Partial | Fetch, URL, Headers, Request, Response, Encoding, Abort, server. | WPT ledgers and type declaration review. |
| `@kedo/stream` | Partial | ReadableStream subset, BYOB pieces, queuing strategies. | Streams WPT ledgers and writable/transform decisions. |
| `@kedo/fs` | Partial | String-oriented read/write/readDir/remove sync and async helpers are exported from `@kedo/fs` and installed on `Kedo.*`; declarations cover sync and async helpers, with `readDir()` returning `Promise<DirEntry[]>`. | Permission/default policy, binary API decision, close/finalize behavior, and linked filesystem fixtures. |
| `@kedo/assert` | Partial | Assertion helpers and `AssertionError`; public declarations are covered by the TypeScript fixture, pending local `tsc`. | Node parity matrix, passing type gate, and runtime fixtures. |
| `@kedo/events` | Partial | `Event`, `EventTarget`, `EventListener`, and `EventEmitter`; `Event.timeStamp`, dispatch-time `currentTarget`/`eventPhase`, and `EventTarget.uncaughtListenerException` are declared, with the misspelled legacy static retained as deprecated. Type fixture coverage is present, pending local `tsc`; focused runtime script is blocked locally by missing `-lJavaScriptCore`. | Web/EventTarget and Node EventEmitter parity ledgers plus linked runtime validation. |
| `@kedo/test` | Partial | `describe`, `test`, hooks, `expect`, mocks, Rust runner bridge. | CLI timeout/filter/reporting fixtures and deterministic failure output tests. |
| `@kedo/ds` | Experimental | Internal `Queue` and `IterableWeakSet` helpers; declarations now explicitly export both and the public fixture covers representative usage, pending local `tsc`. | Keep internal or document as public API with tests. |
| `@kedo/utils` | Experimental | Internal utility helpers, `Deferred`, `promisify`, and async op bridge; representative declarations are covered by the public fixture, pending local `tsc`. | Keep internal or document as public API with tests. |
| `node:*` aliases | Deferred | Not registered by `cli/std_loader.rs`. | Compatibility scope, alias mapping, type declarations, and tests. |

## Native Resources

| Resource | Status | Evidence | Required before Stable |
| --- | --- | --- | --- |
| Runtime context/state | Partial | Main runtime owns `JSGlobalContext`; shared state uses `Rc` and fallible accessors. | Linked missing-state and shutdown lifecycle tests. |
| Module loader | Partial | `CoreModuleLoader` uses rust-jsc typed resolver/fetch/import-meta callbacks and synthetic modules. | Linked file ESM, JSON, Wasm decision, circular import, import-meta, and referrer error tests. |
| Timer queue | Partial | Unsafe `Send`/`Sync` removed; queue unit tests cover add/clear/poll/liveness. | JS-level ref/unref/shutdown and promise interleaving tests. |
| Protected JS handles | Partial | Package sweep finds no live manual `protect()` / `unprotect()` release-path calls. | Linked lifecycle/drop/cancel tests. |
| Private data resources | Partial | `InFlightPrivateData` and `OneShotPrivateData` centralize async and one-shot private-data flows. | Linked wrong-type, failed-restore, cancellation, double-send/read, and GC/drop-order tests. |
| Typed arrays and ArrayBuffer | Partial | Byte-to-JS bridges use owned transfer; reads use safe copied views. | BYOB, Buffer-style source, fetch body, file read, TextDecoder large-input tests and hot-path benchmarks. |
| Inspector/debugger | Deferred | No stable KedoJS inspector API; `docs/INSPECTOR_SCOPE.md` defers debugger/CDP/runtime inspector support for 0.5.0. | Pump/queue contract and smoke tests if included before 0.5.0. |

## Validation Blocker

Runtime execution, WPT smoke, security smoke, and benchmark baselines remain
blocked locally until KedoJS can link against the rust-jsc static
JavaScriptCore artifact or a checked local `RUST_JSC_ARCHIVE`. CoreGTK/system
JavaScriptCore is unsupported for KedoJS because it does not expose the
fork-only APIs.

The local TypeScript declaration gate is also blocked on this machine because
`tsc` is not installed and `npm` is unavailable for a local TypeScript install.
