# Synra Starter

Starter is a native Synra plugin. A single Rust/Wasm component handles the page,
background actions and device events. The desktop host renders every control.

## Try it

1. Build [the plugin](./CONTRIBUTING.md) and install `dist/starter.synra` on two paired computers.
2. Approve execution and enable Starter. Local diagnostics need no additional permissions.
3. To run a round trip, grant both copies `device:send:*` and
   `event:subscribe:_plugin.@synra-plugin/starter.*`. Grant `device:list` on the sender.
   The optional device-change subscription keeps the visible picker current.
4. Open Starter, select a computer and request the remote Starter and SDK versions.
   The page updates on receipt. After five seconds without a reply, controls return
   with a warning. The remote operation may still run. Check its outcome before
   sending again. Starter never retries automatically and ignores late replies.

## Current coverage

| Feature | What to expect on the native desktop host |
| --- | --- |
| Local diagnostics | Plugin, WIT, SDK, host type, language and theme |
| Computer picker | Explicit selection, pagination, offline state and removal |
| Remote diagnostics | A correlated request and reply, including while the receiver page is closed |
| Links and clipboard writes | Choose a preset or submit an HTTP(S) link (2,048 UTF-8 bytes) or a single line of text (4,096 bytes). The receiving host currently refuses the system effects. |
| Selected text | Returns unsupported until an approved selection service is available |
| Application catalog and launch | The receiver currently declines both. Only registered IDs can be opened on a supporting host. |

Use isolated profiles and a trusted network. Loopback checks cover the protocol and native UI.
Drafts stay in the host until you submit. Changing the computer clears the draft.
Physical devices, system IMEs and OS effects still require acceptance.

[Plugin guide](https://synra-app.dev/plugins/getting-started) · [Desktop](https://github.com/synra-rs/synra) · [Issues](https://github.com/synra-rs/synra-plugin-starter/issues)

## License

MIT
