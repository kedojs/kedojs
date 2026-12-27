# Inspector And Debugger Scope

Status date: 2026-06-05

Decision: KedoJS does not ship a stable inspector, debugger, Chrome DevTools
Protocol bridge, VS Code debug adapter, or remote inspector server for the
`0.5.0` hardening target.

`rust-jsc` exposes a direct JavaScriptCore inspector substrate through
`InspectorSessionBuilder`, `InspectorSession`, message wrappers, and an optional
pause-loop callback. That is binding-layer support only. KedoJS does not expose
that substrate as a public runtime feature yet.

The existing CLI `--debug` counters are not debugger attach flags. They do not
start an inspector server, connect an inspector session, or change JavaScriptCore
debugger state.

## Rationale

Debugger integration is not just another host callback. A KedoJS debugger must
define:

- how frontend protocol messages are queued and pumped while JavaScriptCore is
  paused,
- whether pause-loop notifications may wake the runtime without running
  arbitrary JavaScript in a nested debugger loop,
- how inspector messages interact with module loading, microtasks, timers,
  fetch, streams, and shutdown,
- how source URLs, source maps, CLI flags, and user-visible diagnostics are
  reported,
- whether the runtime exposes a local socket, stdio bridge, or in-process
  session API.

Those contracts are not implemented or smoke-tested in KedoJS today. Shipping a
half-feature would create reentrancy and lifecycle risk in the same code paths
that Phase 1 is trying to make type-safe.

## Allowed Internal Use

Internal experiments may use `rust-jsc` inspector sessions only when they stay
out of the stable KedoJS API and follow these rules:

- message callbacks copy borrowed protocol payloads before storing or queueing
  them,
- pause callbacks only enqueue or pump inspector protocol work and never run
  arbitrary JavaScript, release the context, or tear down the runtime,
- all JavaScriptCore handles remain on the JavaScript thread,
- sessions disconnect and clear callbacks before context shutdown,
- experiments are marked unsupported and excluded from release claims.

## Requirements To Include Inspector Before 0.5.0

If this decision is reversed before `0.5.0`, KedoJS must add:

- a documented CLI/API contract for attaching and detaching,
- a bounded message queue or explicit synchronous pump contract,
- smoke tests for connect, send, pause/resume, detach, and context shutdown,
- failure tests for malformed protocol messages and dropped sessions,
- source URL/source map behavior for script and module evaluation,
- release documentation that explains supported debugger clients and known
  limitations.

Until those artifacts exist, inspector and debugger support remains deferred.
