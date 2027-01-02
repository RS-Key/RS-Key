<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# rsk — the device CLI

Use [`rsk`](https://github.com/RS-Key/rsk-cli) to inspect a key, manage
credentials and backups, or provision a board. Plug in one key and start
with `rsk status`. It reports FIDO capabilities, Secure Boot and backup state.

For an interactive view, open the [terminal dashboard](tui.md).
[PicoForge](https://github.com/librekeys/picoforge) is a separate graphical
client for the [same configuration protocol](../protocol.md#11-integration-notes-for-picoforge).

## Match the client to the firmware

| Firmware | rsk | rsk-tui | CTAP vendor command |
|---|---|---|---|
| 0.5.2 | 0.3.65, 0.4.0, 0.5.0 or 0.5.1 | 0.3.29 or 0.4.0 | `0x41` |
| 0.5.3 | 0.4.0, 0.5.0 or 0.5.1 | 0.4.0 | `0x52` |

**Update the clients first.** Finish any backup in progress. Install
rsk 0.5.1 and, if you use the dashboard, rsk-tui 0.4.0. Run `rsk status`
before and after the firmware update. Check that the backup state appears.
The Python CLI 0.4.0 also works with both releases. Earlier clients can
still read standard FIDO information on 0.5.3, but their backup, audit
and configuration commands will fail.

Run `rsk inventory list` to see each key's USB `bcdDevice`. The clients
choose the [vendor command](../protocol.md#9-ctap-authenticatorvendor-0x52--seed-backup-attestation-audit)
for each key separately. They use `0x41` below `0x0C1B` and `0x52`
from `0x0C1B` onward. The [device version](../versioning.md#firmware-version)
can be overridden at build time. If the USB release number is missing
or zero, the clients skip vendor commands. They never retry a failed
request with the other command byte.

## Running it

For a standalone installation, [build the CLI with Go](#without-nix).
If you have the firmware checkout and Nix, run these commands from its root.

```sh
nix develop
rsk status            # FIDO getInfo + secure-boot + backup state
rsk --help            # all command groups
rsk fido --help       # subcommands for FIDO keys
```

Look for `FIDO HID` marked `present`. The `clientPin` field tells you
whether a FIDO PIN is set. If you see `CCID unavailable` alongside
a working FIDO interface, [check the smart card reader](../linux.md)
on Linux or the [Windows setup](../windows.md). USB exposes the two
interfaces separately.

### Without Nix

The Go CLI runs as a single executable on Linux, macOS and Windows.
Use the Go version listed in [go.mod](https://github.com/RS-Key/rsk-cli/blob/main/go.mod).
From a fresh checkout, install it and check which version your shell finds.

```sh
git clone https://github.com/RS-Key/rsk-cli.git
cd rsk-cli
go install ./cmd/rsk
rsk --help
```

Run `rsk --version` and expect `rsk 0.5.1`. If an older copy runs, check `command -v rsk` on
Linux or macOS and `Get-Command rsk -All` in PowerShell. Put the Go
installation directory (`GOBIN`, normally the `bin` directory under
`go env GOPATH`) ahead of the old Python command on your `PATH`.

Scripts can keep using the same commands and flags. Parse JSON fields
by name because whitespace can change. The Go command has no importable
Python package. For automation, use its JSON output or the
[Python SDK](../emulator/sdk/python.md) for emulator control.
On Linux, install the PC/SC libraries, start `pcscd` and configure
[udev rules](../linux.md) for HID access.

The Nix shell also includes `picotool`, `ykman`, `gpg` and the test suites.

CCID reader selection recognizes `RS-Key`, `RSK`, or the firmware's appended
`(rs-key-0001)` USB serial in the PC/SC reader name. Linux pcscd uses the
driver's friendly name in place of the USB product string on some systems.

## Reported firmware version

With rsk 0.5.1 and RS-Key 0.5.3, run `rsk hw --firmware-version info`
to see the compiled release, build default, active version, saved
override and USB build counter. To make the key report 5.8.0 to an
application that checks the version, run the following commands with
only the intended key connected.

```console
rsk hw --firmware-version 5.8.0 --no-reboot
rsk hw --firmware-version info
```

The client reads back the setting. Reconnect the key and run the second
command again. The active version should now read `5.8.0`. Each number
must be between 0 and 255. To restore the build default, run
`rsk hw --firmware-version default`. CCID requests a reboot after
verification unless you pass `--no-reboot`. For FIDO, append
`--transport fido` and reconnect manually after saving. Follow any
PIN and presence prompts. Use a separate command for other hardware
settings.

This setting affects [getInfo and the applets](../versioning.md#firmware-version).
It can affect compatibility with clients that check metadata. It leaves
the firmware image, attestation version, model ID and USB revision intact.

## Command groups

| Connection | Tasks |
|---|---|
| FIDO HID (CTAPHID) | Status, seed backup, audit, soft-lock and attestation |
| CCID (PC/SC) | OpenPGP, PIV, OATH and storage rescue |
| USB BOOTSEL (picotool) | Flashing, Secure Boot and OTP fuses |

Use `rsk <group> --help` for flags and examples.

| Group | What it does | Guide |
|---|---|---|
| `status` | one-shot device overview (FIDO getInfo + secure-boot + backup) | [quickstart](../quickstart.md) |
| `inventory` | fleet enumeration (`list`) + identity proof (`verify`) | [Fleet tooling](fleet.md) |
| `identify` | blink a key's indicator so you can tell it from the others plugged in | [LED](led.md#identify-ctaphid-wink) |
| `backup` | wallet-style seed export / restore / finalize (BIP-39, SLIP-39) | [Seed backup](seed-backup.md) |
| `pair` | guided primary + backup (two independent keys) enrollment | [Backup key](backup-key.md) |
| `lock` | at-rest soft-lock of the FIDO seed (`enable`/`unlock`/`disable`) | [Soft-lock](soft-lock.md) |
| `flash` | check a release image (signature, checksum, provenance), then write it over BOOTSEL | [Supply chain](../supply-chain.md#verifying-a-download) |
| `secure-boot` | secure-boot provisioning + key rotation **(irreversible)** | [Production](../production.md), [OTP fuses](../otp-fuses.md) |
| `otp` | burn and verify keys, automatically seal at boot; `otp status` reads the result **(burn/seal irreversible)** | [OTP fuses](../otp-fuses.md) |
| `fido` | FIDO2 management: `set-pin`, `list-passkeys`, `attestation` | [FIDO2](fido2.md), [Attestation](attestation.md) |
| `led` | LED color / brightness per device state | [LED](led.md) |
| `theme` | check, upload or read the custom display palette | [Display themes](display.md#upload-a-custom-theme) |
| `openpgp` | OpenPGP applet utilities (e.g. `reset` to factory PINs) | [OpenPGP card](openpgp.md) |
| `reboot` | reboot to the app or to BOOTSEL, over CCID | — |
| `audit` | read + cryptographically verify the tamper-evident journal | [Audit journal](audit.md) |
| `offboard` | guided full wipe + signed receipt; prompts for a replug **(destructive)** | [Fleet tooling](fleet.md) |

> **Check which OTP you mean.** `rsk otp` programs permanent RP2350
> fuses. For codes typed by the keyboard, use [OTP slots](otp.md)
> with `ykman`.

### Storage initialization and upgrades

Storage v2 initializes wholly erased storage and migrates readable legacy
storage automatically during boot, before ordinary applets or seed/PIN
provisioning run. Firmware upgrades require no storage command or physical
confirmation. Use `rsk storage status` to read the resulting state.

If an upgrade leaves only the Rescue applet available, run
`rsk storage status` before attempting any recovery command.
With CLI 0.3.65 or later and firmware 0.5.3 or later you may see

```text
storage v2: recovery required
recovery stage: legacy counter pages
```

The second line goes to standard error. In this example the key stopped
while checking the old counter partition. A read failure and unexpected
page contents can both stop that check. The query reads the saved step
without changing the device. Firmware 0.5.0 through 0.5.2 reports only
the first line. See [Rescue status codes](../protocol.md#7-rescue-applet-rs-key-configuration-conduit)
for all steps.

If the key reports `mounting authenticated storage`, the firmware stopped
while opening or maintaining the v2 store. The same step runs on later boots.
Report which upgrade first failed and whether the key ran older firmware
again afterwards. A successful read on an older version does not establish
that the v2 records agree. Avoid switching versions to collect this history.

Keep the key and any existing backup intact. Report the two versions,
board, flash size, image name and status lines. Keep flash contents,
private keys and PINs out of public reports. Do not initialize the key
or import a legacy store just to diagnose the failure.

Migration preserves readable routed values and existing keys, needs temporary
main-partition space for its manifest and counter backups, and refuses before
counter erasure if those backups cannot be verified. An interrupted migration
resumes automatically at the next boot. A known SDK E10 padding suffix in an
otherwise unused counter sector is ignored by the legacy reader. Other occupied
page data still requires a compatible storage layout. Keep an independent backup before an
upgrade.

Damaged v2 authority, unreadable storage or a malformed legacy page layout
keeps the device in CCID rescue mode. Automatic boot never erases occupied
storage to turn it into a fresh device. The attended `rsk storage initialize`
and `rsk storage import-legacy` commands remain recovery tools, with physical
confirmation; normal initialization and upgrades do not need them.

If a setup attempt returned `6581`, preserve the flash image.
Both commands check for an interrupted import first.
A damaged page marker can stop that check before either command writes.
Older firmware can also report an unreadable OTP key in this state, even
when the key is readable.

Import trusts the legacy records currently readable. It cannot reconstruct a
record already discarded by CRC or identify damage that already formed a valid
legacy record. After activation, integrity is checked before codec interpretation;
remaining v2 witnesses prevent unavailable authority from falling back to legacy. An activated v2 store
requires v2-aware firmware: downgrading to the old backend is unsupported.
Preserve the flash image when recovery fails; initialization does not repair
occupied media. Endurance costs and remaining freshness limits are described
in [Limitations](../limitations.md).

The software emulator follows the same automatic initialization, migration and
recovery rules. Existing images retain their magic and geometry. Authority is
bound to the configured serial.

## Conventions

These hold across the whole CLI, so each group's guide does not repeat them.

### Entering a PIN

Every command that needs the **FIDO2 clientPIN** accepts it the same way: pass
`--pin <value>` for scripting, **or** omit it and `rsk` prompts interactively
(hidden input). You never have to remember which form a given command supports.

```sh
rsk backup export --pin 1234     # explicit, for scripts / CI
rsk backup export                # prompts:  FIDO2 PIN:
```

The prompt is **only** shown when the device actually has a clientPIN set. A
touch-only key is never asked, so the plug-and-touch flow is unchanged. If stdin
is not a terminal (a pipe) and no `--pin` was given, `rsk` skips the prompt and
lets the device report `device requires a PIN` rather than hanging. The
PIN-gated commands are:

- `backup export` / `backup restore`
- `audit log` / `audit verify`
- `lock enable` / `lock disable`
- `inventory verify`
- `fido list-passkeys`, `fido attestation import` / `clear`
- `fido set-pin`: `--pin` is the *current* PIN when changing. `--new-pin` sets
  the new one (prompted, with confirmation, if omitted)

This is always the FIDO2 clientPIN (the one `rsk fido set-pin` manages), never
an OpenPGP PW1/PW3 or a PIV PIN. Those are entered only in their own tools
(`gpg`, `ykman`).

### Touch

Operations that release or sign over a secret require a **physical touch**: a
press of the BOOTSEL button while the LED blinks, within a 30-second window.
`rsk` prints `touch the device …` to stderr before blocking. Touch-gated
commands include `backup export`/`restore`/`finalize`, `audit verify`,
`inventory verify`, `lock enable`/`disable`, and `fido attestation import`/
`clear`. Read-only commands (`status`, `inventory list`, `*/status`) need no
touch. `audit log` needs one only on a device with no PIN (the PIN token gates
it otherwise).

**One press approves one operation.** Consent is per-operation, so a press is
spent the moment the ceremony it approved returns. Holding the button through a
second prompt does nothing: lift your finger and press again. This matters
because requests from every transport are serialised, so a browser, `gpg` and
`ykman` can queue behind each other — without the rule, one long hold would
approve whatever ran next. The touch window is 30 seconds by default and never
shorter than 10, even if the device config asks for less.

### Machine-readable output

`status` and `inventory list` take `--json` for scripting: a stable object you
can pipe to `jq`. Everything else is human-formatted text.

```sh
rsk status --json | jq '.serial, .secure_boot, .fido.clientPin'
rsk inventory list --json        # one JSON object per connected key, per line
```

From firmware build `0x0BFB`, both commands report the page 1 and 2
bootloader and Non-secure lock copies separately from hardening.
`secure_boot.policy` contains `page1_lock_complete`, `page2_lock_complete`
and `hardening_complete`. An unreadable page has a `null` result. An older
firmware response leaves the whole policy object `null`.

If Secure Boot is enabled and both locks are complete, an older device
can still have [incomplete hardening](../production.md#completing-older-debug-hardening).
`rsk secure-boot status` in BOOTSEL shows the individual debug flags.

After a jump in rollback versions, older firmware can underreport the
floor in `rsk status`. In BOOTSEL, `rsk secure-boot status` from rsk
0.3.59 or later reads OTP directly and uses the highest set bit after
majority voting, just as the boot ROM does.

### Irreversible actions

Destructive or fuse-burning commands (`offboard`, `secure-boot`, `otp`,
`lock enable`, `openpgp reset`) require a **typed confirmation**: you type an
exact token (e.g. `LOCK-SEED`) rather than pressing a single key. Anything else
aborts. The OTP and secure-boot rituals burn one-time-programmable fuses and
cannot be undone. Read [Production setup](../production.md) before running them.

`secure-boot harden` programs both `DEBUG_DISABLE` and
`SECURE_DEBUG_DISABLE`, plus the glitch policy, and verifies all eight CRIT1
copies. Interrupted writes can be retried while page 1 remains writable.
`secure-boot lock` refuses incomplete hardening; cold-boot and debug-denial
checks on the board still precede enforcement and page locking.

### Errors and exit codes

On failure `rsk` prints `error: <message>` to stderr and exits non-zero (`1`),
so it composes in scripts. A device-reported status is surfaced with its CTAP
code where it helps (e.g. a wrong PIN, a sealed export window, a missing OTP
DEVK) instead of a bare stack trace.

## Where next

- A linear first-run walkthrough: [Quick start](../quickstart.md).
- The read-mostly TUI companion: [Terminal cockpit](tui.md).
- Each task in depth via the [Command groups](#command-groups) table above.

## For contributors

The [CLI source](https://github.com/RS-Key/rsk-cli/tree/main/internal/rsk)
defines command groups and flags in `cli.go`. Start in `fidodev.go` for HID
and `ccid.go` for PC/SC. The tests use simulated transports. Run them
from the CLI checkout without plugging in a key.

```sh
go test ./...
```

To check the examples against adjacent firmware and dashboard checkouts,
run the [compatibility checks](https://github.com/RS-Key/rsk-cli/blob/main/CONTRACTS.md).
The firmware flake also runs these checks against its pinned clients.

Host-tool changes like these do **not** bump the firmware `bcdDevice`. See
[Versions](../versioning.md).
