<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

<a id="try-a-display-key-in-a-browser"></a>

# Run a virtual key in your browser

Open [RS-Key Emulator](https://emu.rskey.dev/) and wait for the display to
light up. You can try a passkey or send a smart card command without installing
a driver. The first key is temporary. Reloading the tab discards it.

**Use test credentials only.** This tab runs both the virtual key and the
client. You choose the test site's identity. Other sites and applications
cannot use the key. To test a real browser prompt, [connect a desktop
key](first-key.md) instead.

## Register and sign in

1. On the virtual screen, tap **Continue without PIN**. This skips the
   optional PIN for the device menus. A FIDO PIN protects different operations.
2. Choose **Requests → WebAuthn → Create passkey**. Start with the
   **Standard passkey** preset. Check the key name, account and relying
   party (RP). Open **Preview JSON** to see the parameters or **Edit JSON**
   to change them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/emulator/requests-dark.png">
  <img src="../images/emulator/requests-light.png" width="1440" height="900" loading="lazy" alt="The WebAuthn form pairs the test origin and preset above the account fields. Send stays at the bottom of the window.">
</picture>

Choose **Send**. Check the account and RP on the virtual screen, then tap
**Save**. Choose **Authenticate** in the result and send the sign-in request.
Press **Hold to approve** on the virtual screen until the bar fills.
Check the signature result, account and counter. A fresh passkey should
go from 0 to 1 on its first sign-in.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/emulator/web-dark.png">
  <img src="../images/emulator/web-light.png" width="1440" height="900" loading="lazy" alt="Focus shows a sign-in waiting for a long press on the virtual touchscreen.">
</picture>

On a button board, use **Press BOOT** or Space to approve. Choose **Deny**
to refuse. **Cancel** stops a pending request from the client. Start a new
attempt with a fresh challenge. To inspect an exchange, open **Timeline**
and select the request or its reply.

## Send a device command

The [desktop client](desktop.md#send-a-request-without-a-usb-driver) offers
the same **Requests** panel. Choose the active key first. Each key handles
one request at a time.

| In Requests | First test | What to check |
| --- | --- | --- |
| CTAP2 | Send **GetInfo** | Status `0x00` and the capabilities advertised by the running firmware |
| OpenPGP, PIV or OATH | Send **Select application** | Status bytes `90 00` for the selected applet |
| Raw | Choose CTAP and enter `04` in hex | The same GetInfo reply as the structured command |

For CTAP2, select a subcommand and review its CBOR parameters before
sending. The vendor command follows the key's USB version. Raw sends the
bytes you enter. Commands that need PIN or user verification still require
authorization. Use a disposable key for changes to credentials or settings.
Keep request data, replies and screenshots private.

## Load firmware

Choose **New key** and give the key a name. Use **RP2350-One** or
**Token2 Pico** for buttons, or **RP2350-Touch-LCD-2.8** for touch input.
Choose the firmware source and start the key.

| Source | What to supply |
| --- | --- |
| RS-Key 0.5.3 | The hosted page includes an image for each board. |
| Release | A [release tag](https://github.com/RS-Key/RS-Key/releases) such as `v0.5.3` |
| Preview | The build's run number and attempt, for example `12345:1` |
| Local UF2 | A file built for the selected board. Use **Choose UF2** to open it locally. |

Turn off **Temporary key** before starting to keep the key in this browser.
The **Library** lists saved keys. Only one tab can open a given saved key
at a time. Stop it before opening it elsewhere or choosing **Update firmware**.
**Replace firmware** uses the existing virtual flash. Try unfamiliar firmware
on a temporary key first.

The browser stores flash, fuses and firmware in IndexedDB for this site and
browser profile. Anyone with a copy can use the credentials. Clearing site
data removes saved keys. Keep the tab open for the entire test, including
the client side of a passkey exchange.

## Build the page

Start in the [rsk-emu checkout](install/source.md#prepare-the-checkout).
Install Binaryen and check that `wasm-opt` runs in this terminal.
Use the version of `wasm-bindgen-cli` pinned in `web/Cargo.toml`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
cargo emu web
python3 -m http.server --directory target/web --bind 127.0.0.1 8000
```

Open [localhost:8000](http://localhost:8000/). Keep the server running.
Use HTTPS on a remote host. Serve the whole directory, including both
WebAssembly modules, the worker and the boot ROM.

By default the page fetches the pinned firmware when needed. To include
the same files as the hosted page, set `RSK_EMU_WEB_FIRMWARE` to a directory
with the three [0.5.3 release files](https://github.com/RS-Key/RS-Key/releases/tag/v0.5.3)
before running `cargo emu web`. The builder checks their sizes and SHA-256
digests. Keep the original filenames.

- `rs-key-v0.5.3-default.uf2`
- `rs-key-v0.5.3-token2-pico.uf2`
- `rs-key-v0.5.3-display.uf2`

<a id="what-it-does-not-do"></a>

For OS integration and attestation trust, see [what a successful test
proves](limits.md#requests-in-the-emulator).

## Embedding the emulator

The WebAssembly host also works with clients that provide their own WebAuthn
adapter. An adapter can
set credential blobs, PRF inputs and large blob operations on `Call` before
`Board.start`. Supply the WebAuthn PRF salt hashes, a fresh IV for each
exchange and a fresh nonce for each encrypted blob write. Compress large
blobs with raw DEFLATE and pass the original byte count separately. The
host handles both direct blob operations and the RS-Key encrypted array.

Poll `Board.packet()` while a call is running. Each entry describes one CTAP
request or reply, timed in emulated milliseconds from the start of the call.
PIN/UV commands and sensitive extension exchanges expose only the command,
status, length and time. Other packets can identify an account. Keep traces
private and discard them after inspection. Read PRF results from the outcome
only for the chosen credential. Never log or persist the results.

## Check the Playground bindings

Run the check from `rsk-emu` with your display file at `target/display.uf2`.
Use a separate checkout of [RS-Key/demo](https://github.com/RS-Key/demo).
Install its dependencies with Node 24 and `npm ci`. Pass the checkout as
the third argument to run the extension checks with the Playground parser.

```sh
node web/test/boot.mjs target/web target/display.uf2 ../demo
```

This checks CTAP packets, PRF, largeBlob and signatures after reloading the
virtual key. Keep the generated JavaScript and WebAssembly together when
testing a new build in the Playground. Its handwritten declarations and
the browser UI live in the demo repository.
