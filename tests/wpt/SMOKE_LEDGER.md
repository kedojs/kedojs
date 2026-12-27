# WPT Smoke Ledger

Generated from `tests/wpt/smoke.json` by `scripts/wpt_smoke.py`.
The `expected` column is the linked-run acceptance target, not local
evidence until `make wpt-smoke` runs against static rust-jsc.

## Totals

- `fail`: 0
- `pass`: 7
- `skip`: 0

## Cases

| Area | Feature | Case | Expected | Source | Notes |
| --- | --- | --- | --- | --- | --- |
| streams | ReadableStream constructor | `streams-readable-constructor` | `pass` | `references/wpt/streams/readable-streams/constructor.any.js` | Constructor and queuing strategy smoke coverage. |
| streams | ReadableStreamDefaultReader | `streams-readable-default-reader` | `pass` | `references/wpt/streams/readable-streams/default-reader.any.js` | Reader locking, closed promises, cancellation, and rejection behavior. |
| fetch | Headers structure | `fetch-headers-structure` | `pass` | `references/wpt/fetch/api/headers/headers-structure.any.js` | Baseline Headers constructor and interface structure. |
| fetch | Headers basic behavior | `fetch-headers-basic` | `pass` | `references/wpt/fetch/api/headers/headers-basic.any.js` | Constructor inputs, append/set/get/delete/has, and iterator behavior. |
| fetch | Request structure | `fetch-request-structure` | `pass` | `references/wpt/fetch/api/request/request-structure.any.js` | Request method, URL, headers, mode, cache, redirect, credentials, and body surface. |
| fetch | Response.json | `fetch-response-static-json` | `pass` | `references/wpt/fetch/api/response/response-static-json.any.js` | Response.json status/header/body encoding behavior. |
| fetch | Response.redirect | `fetch-response-static-redirect` | `pass` | `references/wpt/fetch/api/response/response-static-redirect.any.js` | Redirect status validation, default status, and Location header behavior. |
