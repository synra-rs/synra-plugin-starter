# Plugin development

Use the pinned Rust toolchain and commit `Cargo.lock`. The SDK and CLI share the reviewed
[Core revision](https://github.com/synra-rs/synra-core/commit/bc5c46b87a19c4d15e763906828cc159efff4100).

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
cargo +1.88.0 check --locked --all-targets
cargo +1.88.0 check --locked --target wasm32-unknown-unknown
cargo install synra-plugin-cli --git https://github.com/synra-rs/synra-core.git --rev bc5c46b87a19c4d15e763906828cc159efff4100 --locked
synra-plugin build
synra-plugin verify --dir dist
synra-plugin pack --dir dist --out dist/starter.synra
```

The CLI encodes the Rust module into a component. The local archive contains the manifest and
component. Keep temporary credentials outside the package. The local test build is unsigned.
CI verifies the real binary, import declarations and archive construction.

## Boundaries

- `src/guest.rs` exports the shared instance. The manifest lists the actions the host may route.
- `src/view.rs` owns the session and revision. Its modules own selection, presentation and the
  current exchange. The host validates the control tree and delivers only current interactions.
- `src/actions.rs` validates and queues outgoing requests. `actions/receiver.rs` checks the
  sending plugin, device, payload and platform grants. Never substitute a file path for an
  application ID or a clipboard read for selected text.
- `actions/tickets.rs` keeps at most 32 outstanding requests in instance memory. Background
  actions use a unique `requestId` outside the reserved `view/` prefix. Only the first matching
  response can complete a live request. A new action evicts the oldest background entry at
  capacity. `starter.response-poll` consumes a completed result once. Set a deadline in the caller.

## Integration

Place matching checkouts of `synra-core`, `synra-plugin-starter` and the desktop repository in
sibling directories. From the desktop root, run `.\scripts\starter.ps1` in PowerShell 7.
Use `-HostOnly` to omit the GPUI window. The script rebuilds the component, creates a local
package, pairs two temporary profiles and drives the same plugin on both ends.
Only the local rehearsal uses automatic grants. Platform permissions stay off.

Check the receiving profile with no page open. Confirm queued and completed states separately,
rejected platform actions, invalidated selection on unpair and teardown on revocation.
Window captures are under `target/render-starter/` in the desktop checkout.
Report physical device tests and OS results separately.
