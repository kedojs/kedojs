# KedoJS Security Defaults

Status: 0.5.0 hardening document. This records the current defaults and the
remaining release blockers; it is not a claim that KedoJS has a complete
permission model.

## Current Defaults

| Surface | Current default | Owning files | Release status |
| --- | --- | --- | --- |
| Fetch TLS | HTTPS fetch uses `hyper-rustls` with native root certificates. Loading the root store is fallible and there is no insecure TLS bypass in the runtime path. | `packages/kedo_std/http/fetch.rs`, `packages/kedo_web/http/fetch.rs` | Good default; add linked TLS smoke tests. |
| Fetch redirects | Sensitive credentials are stripped on cross-origin redirects in the Rust fetch client. | `packages/kedo_std/http/fetch.rs` | Keep testing redirect and credential behavior. |
| HTTP server binding | `Kedo.serve` defaults to `127.0.0.1:8080`. Public binding requires an explicit `hostname`, such as `0.0.0.0`; explicit `port: 0` is preserved for ephemeral local binds, and native port input is rejected unless it is an integer in `0..=65535`. | `kedo_js/@std/web/Server.ts`, `packages/kedo_web/http/server.rs` | Good default; add linked JS smoke coverage. |
| HTTP server TLS | Plain HTTP is the default. TLS is enabled only when PEM certificate and key strings are provided to `Kedo.serve`; the public JS wrapper rejects partial key/cert input, empty PEM strings, and unsupported `keyFormat` values before server startup. DER string input is rejected until a binary certificate/key API exists. Server TLS uses `tokio-rustls` and does not request client certificates. | `packages/kedo_std/http/http_server.rs`, `packages/kedo_web/http/server.rs`, `kedo_js/@std/web/Server.ts` | PEM path wired and JS-boundary validation covered by `tests/security/server_security.test.js`; run linked TLS smoke tests and decide whether mTLS is post-0.5. |
| Filesystem APIs | Read, write, readDir, and remove use host filesystem paths supplied by the script. There is no permission prompt, allowlist, denylist, or root sandbox yet. | `kedo_js/@std/fs/index.ts`, `packages/kedo_fs/file.rs` | Release blocker unless intentionally documented as unrestricted local-script behavior. |
| Process and environment | KedoJS does not currently expose a stable `process.env`, `Kedo.env`, child-process, or shell API from the standard library. The CLI uses host argv and exit codes internally. | `cli/main.rs`, `kedo_js/@std/index.ts` | Good default by absence; keep new APIs gated by an explicit security review. |
| Network client access | `fetch` can reach network URLs supplied by the script. No permission gate is implemented. | `kedo_js/@std/web/Fetch.ts`, `packages/kedo_std/http/fetch.rs` | Documented current behavior; permission vocabulary remains open. |
| TCP primitives | Rust TCP primitives exist in `kedo_std` but are not exposed as a stable JavaScript API. | `packages/kedo_std/net/tcp.rs` | Keep unexposed until lifecycle, permissions, and tests are done. |

## Required Smoke Tests

These are the minimum P0.9 tests before calling security defaults complete:

1. `fetch("https://valid-host")` succeeds with native roots in a linked
   JavaScriptCore environment.
2. `fetch("https://expired-or-self-signed-host")` rejects without an insecure
   bypass.
3. `Kedo.serve(handler)` listens on loopback by default.
4. `Kedo.serve({ hostname: "0.0.0.0", handler })` is the explicit public-bind
   path.
5. `Kedo.serve` with PEM `key` and `cert` serves HTTPS, while missing paired
   TLS fields and unsupported DER input fail with explicit errors.
6. Filesystem operations either remain documented as unrestricted local-script
   host access or move behind a real permission model.
7. Adding any process, environment, child-process, TCP, UDP, DNS, or TLS API
   requires an owning security-default row before release.

`make security-smoke` now runs the local server security fixture for loopback
binding, explicit public binding, and JS-boundary TLS option rejection. Local
execution still needs a linked JavaScriptCore library.

## Open Decisions

- Whether 0.5.0 ships without a permission model but documents KedoJS as a
  local-script runtime with host filesystem and network access.
- Whether the server default should also warn when a user explicitly binds a
  public interface without TLS.
- Whether a test-only insecure TLS mode is needed for fixtures. If added, it
  must be feature-gated, unavailable by default, and rejected from release
  examples.
- Whether server TLS should expose binary DER certificate/key inputs after
  0.5.0. PEM strings are the only 0.5.0 server-TLS input form.
- Whether server TLS should support client-certificate authentication before
  the server API is stable.

## Rule

New capabilities default to unavailable or local-only. Public network exposure,
filesystem mutation, process/environment access, child processes, and insecure
TLS must be explicit and documented before they can be treated as stable.
