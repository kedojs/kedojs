# WPT Smoke Harness

This directory tracks the first Web Platform Tests smoke subset for KedoJS.
The runner reads selected upstream files from the sibling `../references/wpt`
checkout, adapts them with a minimal testharness surface, and executes them
through the KedoJS CLI.

Run from `kedojs/`:

```bash
make wpt-preflight
make wpt-smoke
```

`make wpt-preflight` validates the manifest, rewrites
`tests/wpt/SMOKE_LEDGER.md`, lists the configured cases, and prepares adapted
fixtures without requiring linked JavaScriptCore execution.

Artifacts are written to `target/wpt-smoke/generated` and
`target/wpt-smoke/logs`. The manifest currently covers two Streams files and
five Fetch API files across Headers, Request, and Response static helpers.
Broader WPT coverage should be added by expanding `smoke.json`, not by adding
ad hoc scripts.
