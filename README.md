# KedoJS

![KedoJS](./docs/logo-sm.jpg)

Kedo is a JavaScript runtime powered by JavaScriptCore.

KedoJS is being hardened toward the `0.5.0` production-grade milestone. The
current tree is still experimental: APIs may change while the runtime migrates
to the new local `rust-jsc` API, adds WPT-backed WHATWG compliance, and closes
the safety and lifecycle blockers tracked in `../docs/kedo-master-plan.md`.

Security defaults and known permission-model gaps are tracked in
[`docs/SECURITY_DEFAULTS.md`](docs/SECURITY_DEFAULTS.md).
The local release checklist is tracked in
[`docs/RELEASE_HARDENING.md`](docs/RELEASE_HARDENING.md).
API and conformance status is tracked in
[`docs/API_STATUS.md`](docs/API_STATUS.md).
Panic-boundary audit status is tracked in
[`docs/PANIC_BOUNDARY_AUDIT.md`](docs/PANIC_BOUNDARY_AUDIT.md).
Inspector/debugger scope is tracked in
[`docs/INSPECTOR_SCOPE.md`](docs/INSPECTOR_SCOPE.md).
Runtime ownership and async lifecycle contracts are tracked in
[`docs/RUNTIME_ARCHITECTURE.md`](docs/RUNTIME_ARCHITECTURE.md).

## Installation

```bash
brew install kedo
```

## Usage

```javascript
// myscript.js
const response = await Kedo.fetch(
  "https://jsonplaceholder.typicode.com/todos/1",
);

console.log(response.title);

Kedo.writeFileSync("todos.json", JSON.stringify(response));

const content = Kedo.readFileSync("./todos.json");

console.log(content);

setTimeout(() => {
  console.log("Hello from KedoJS!");
}, 1000);
```

```bash
kedo run myscript.js
```

## Roadmap

Roadmap to v0.5.0

- [ ] File System
  - [x] readFile
  - [x] readFileSync
  - [x] writeFile
  - [x] writeFileSync
  - [x] readDir
  - [x] readDirSync
  - [ ] stat
  - [ ] statSync
  - [ ] unlink
  - [ ] unlinkSync
  - [ ] mkdir
  - [ ] mkdirSync
- [x] Console API
- [x] HTTP Server
  - [x] serve
- [x] Web API
  - [x] Fetch
  - [x] URL
  - [x] URLSearchParams
  - [x] Headers
  - [x] Request
  - [x] Response
- [ ] OS
- [x] Timers
  - [x] setTimeout
  - [x] setInterval
  - [x] clearInterval
  - [x] clearTimeout
- [x] ES Modules
- [ ] REPL
- [ ] Buffer
- [ ] Errors
- [ ] Crypto
- [ ] Process
- [x] Query String
- [x] Events
  - [x] EventEmitter
  - [x] TargetEvent
- [ ] Streams
  - [x] Readable
  - [ ] Writable
  - [ ] Duplex
  - [ ] Transform
