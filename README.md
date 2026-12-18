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
   The page updates on receipt. After five seconds without a reply (40 seconds for
   links, clipboard writes and app launches), controls return with a warning. The remote operation may still run. Check its outcome before
   sending again. Starter never retries automatically and ignores late replies.

## Current coverage

| Feature | What to expect on the native desktop host |
| --- | --- |
| Local diagnostics | Plugin, WIT, SDK, host type, language and theme |
| Computer picker | Explicit selection, pagination, offline state and removal |
| Remote diagnostics | A correlated request and reply, including while the receiver page is closed |
| Links | Choose a preset or submit an HTTPS link (2,048 UTF-8 bytes). On Windows, grant the receiving plugin `platform:open-url` and review the destination on Home within 30 seconds. Approval hands the reviewed URL to the OS. A successful reply does not guarantee the page loaded. Never send private links or tokens over the unencrypted connection. |
| Clipboard writes | Send one line (1,024 UTF-8 bytes). On Windows, grant the receiving plugin `platform:write-clipboard`, open Home and review the text within 30 seconds. Only explicit approval can replace the clipboard. Never send secrets over this unencrypted connection. Closing the sender page cannot recall a delivered request. |
| Selected text | On Windows, grant `platform:read-selection`. Select one line in an accessible editor before sending the request. On the receiving computer, preview the selection on Home and share once. This releases the previewed text to the plugin for transmission over an unencrypted connection. Never share secrets. The clipboard is untouched. |
| Application catalog and launch | On Windows, register local applications in Settings, then grant the receiving plugin `platform:open-path`. Only registered names and IDs are shared. Each launch requires approval on Home. Re-register an updated executable. |

Use isolated profiles and a trusted network. Loopback checks cover the protocol and native UI.
Drafts stay in the host until you submit. Changing the computer clears the draft.
Physical devices, system IMEs and OS effects still require acceptance.

[Plugin guide](https://synra-app.dev/plugins/getting-started) · [Desktop](https://github.com/synra-rs/synra) · [Issues](https://github.com/synra-rs/synra-plugin-starter/issues)

## Selection limits

The recipient has 30 seconds to decide. Only one selection of up to 500 characters and 1,024 UTF-8 bytes is accepted. Leading or trailing whitespace, hidden controls, password fields and editors without an accessible selection are rejected. Closing the sending page stops waiting but cannot recall a delivered request.

## License

MIT
