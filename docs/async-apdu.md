<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# Async APDU v1

A client that needs progress or cancellation can wrap an APDU for the
currently selected applet. Ordinary APDUs still block and use CCID time
extensions. The reader's secure PIN entry and the HID interfaces have
separate protocols. While a command owns the slot, a competing
PC_to_RDR_Secure fails with CMD_SLOT_BUSY (E0). It collects no PIN.

Hold a PC/SC transaction on slot 0 from SELECT through the last response
fragment. The key sees one USB session and cannot distinguish processes
sharing the reader. A process with access to the host transport can observe
the exchange, interrupt it or reset the card. Protect the connection and
keep the identifiers and payloads out of logs.

## Try a read

With a disposable [raw emulator](emulator/protocol-tests.md#socket-tests)
on the default ports, run this from the firmware checkout.

```sh
nix develop -c python tests/emu.py tests/44_async_apdu.py
```

The test compares blocking and wrapped requests on eight applets. To try
the same client through PC/SC, import a test key through USB/IP and pass
its exact reader name. This example reads only the OpenPGP version.

```sh
python tests/async_apdu.py --reader 'READER NAME'
```

Install pyscard in the environment with the test reader. The example
locks the card before SELECT. If the driver rejects an empty discovery
reply, it starts a fresh transaction, selects OpenPGP again and reads
the version in blocking mode. It never retries EXECUTE. To request
cancellation at a prompt, pass `on_prompt=lambda state: True` to
`execute`. Inspect the terminal state even if the request raced with
approval.

## Discovery

After the usual SELECT, send `A0 7B 01 00 04 CLA INS P1 P2 00`. The four
data bytes are the proposed inner header. The probe leaves selection,
authentication and any buffered response alone. A successful response for
OATH CALCULATE on an enabled OATH applet looks like this.

```text
52 4B 01 01 01 0B F6 0B F4 0C 00 00 32 13 88 90 00
```

Fields use unsigned big-endian integers. Offsets exclude the outer status
word.

| Offset | Bytes | Meaning |
|---|---|---|
| 0 | 3 | Magic `52 4B`, version `01` |
| 3 | 1 | Bit 0 supports cancellation during a prompt. Bit 1 supports the FIDO polling profile on this selection |
| 4 | 1 | `01` can wrap this header, `00` unavailable. Applet permissions and arguments are still checked at execution |
| 5 | 2 | Maximum inner APDU including header and lengths, 3062 |
| 7 | 2 | Maximum inner response body, 3060 |
| 9 | 2 | Maximum applet command chain data, 3072 |
| 11 | 2 | Suggested interval between polls in milliseconds, 50 |
| 13 | 2 | Client inactivity limit in milliseconds, 5000 |

An empty reply, unsupported command or unrecognized version does not
establish support. A client can use the ordinary command after a failed
probe if the connection and selection are still valid. Some PC/SC stacks
surface an empty answer as a card connection error. Reconnect and select
again if the session is uncertain. Never use a device
name, USB identifiers or a firmware revision to infer support.

## Commands

Each command starts with `A0 7B 01 op`, then ISO 7816 short or extended
Lc, data and optional Le of the same width. An absent Le permits 256
bytes in short form and the full frame in extended form. Zero Le requests
the maximum for its width. SW1 and SW2 do not count toward Le.
Use zero Le for discovery, prepare and execute. Poll with room for at
least five bytes. Only the exact class and instruction identify controls.
Set reserved bits to zero and reject unknown fields or states.

| op | Command | Data | Response before outer `90 00` |
|---|---|---|---|
| `00` | CAPABILITIES | Proposed four-byte header | Discovery record above |
| `01` | PREPARE | Inner length (2), first min(length, 32) bytes of the inner APDU | Fresh 16-byte identifier |
| `02` | EXECUTE | Identifier, remaining bytes of the APDU in order | `01 00` on acceptance |
| `03` | POLL | Identifier, output offset (2), initially zero | Progress or result fragment |
| `04` | CANCEL | Identifier, output offset (2) | Progress or result fragment |
| `05` | CONTINUE | Previous identifier, then PREPARE data | New 16-byte identifier |

While a command runs or its result awaits collection, the reader
handles control frames up to 27 bytes, including extended length fields. A repeated EXECUTE can therefore return busy
(`69 85`) for a longer frame or stale (`6A 88`) for a shorter one.
Neither response tells you whether the original command succeeded.

PREPARE stages a prefix for up to five seconds without calling the applet.
Even a 3062-byte command fits. The largest EXECUTE uses 16 + 3030 data
bytes and at most nine bytes of framing. EXECUTE consumes the reservation
once. Use one identifier per command. A new selection, power transition
or USB reset invalidates earlier identifiers. While running or returning
a result the key refuses a competing SELECT with `69 85`. A reset aborts
the exchange. Loss of the client during a command or response resets the
card when its lease expires. The HID session has its own lifecycle.

SELECT by AID, recursive controls and the FIDO polling or END protocol
cannot be wrapped. Use ordinary SELECT first. For FIDO over v1, send
the inner CTAP command with P1 and P2 zero. A chained segment is a
command in its own right. On `90 00` for a non-final input segment use
CONTINUE for the next segment. On an **inner** `61 xx` use CONTINUE
with the applet's usual GET RESPONSE or OATH SEND REMAINING. Read every
fragment of the preceding result first. A control poll never acts as GET
RESPONSE.

## Progress and results

Poll once after the receipt. After a progress response, wait at least
50 ms before polling again. This limits the sample client to 20 progress
polls per second. Read ready fragments without that delay. Set your own
overall deadline and a timeout for individual reader calls. The sample
bounds the time between calls but cannot interrupt a blocked driver.

A progress response contains two bytes. State `01` means processing,
`02` waiting for a button, `03` waiting for a decision on the display and
`04` waiting for on-device PIN entry. Flag bit 0 means the current prompt
can be cancelled. Bit 1 means a cancellation was requested. A request
can race with approval. Keep polling until the key reports the outcome.
A late cancel reads the original result. It cannot undo a write,
restore a consumed authorization or roll back a counter.

A terminal response has a state byte, flags, total inner response length
(2 bytes, including the original SW) and the next fragment of that
response. State `10` means the applet returned a result, including an
applet error. States `11`, `12` and `13` mean the key observed a decline,
a user timeout or a cancellation, respectively. A command without a
distinct cause returns `10`. Flag bit 2 means more bytes remain. Every
other terminal flag is zero. Read at most min(Le, 3060) minus four
inner bytes per poll. Advance the offset by exactly the fragment size.
Do not act on any data until the complete response and both status
words have arrived.

Each fragment is consumed as the key hands it to the transport. The
last fragment ends the operation. Result retention is five seconds
from completion, including partial reads. Polling while work is running
refreshes only the client's lease. It never extends a prompt, PIN/UV
authorization, the reset window or the result deadline.

| Outer SW | Meaning |
|---|---|
| `90 00` | Control succeeded. Inspect the state and, on completion, the inner SW |
| `67 00` | Bad length, offset or Le |
| `69 85` | Busy or command unavailable for this selection |
| `6A 86` | Unknown version or operation |
| `6A 88` | Unknown, expired, wrong or consumed identifier |

After sending EXECUTE, a lost reply, unknown state, malformed result,
disconnect or elapsed client deadline can leave the outcome **unknown**.
Do not replay the command, switch to blocking transport or try HID.
Discard incomplete bytes. Reconnect and check the application state
before deciding how to proceed. A timeout on the host gives no evidence
about the user's decision.

For example, a lost HOTP reply can still advance the counter. Check
the verifier's resynchronization procedure before requesting another
code. Reinstalling older firmware cannot undo a signature or restore
the previous contents of flash. Before changing builds, also check
[how sites handle a change in signature counters](guides/fido2.md#switching-builds-with-the-global-counter).
