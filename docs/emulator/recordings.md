<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# Record and measure a session

Open a recording to see when a request arrived, how the user answered
and how long USB took to reconnect. Keep the application result alongside
it. A key can close cleanly after refusing a sign-in.

<div data-session="record"></div>

[Repeat this exercise on your computer](#record-a-marker-without-usb)
or [trace one CI attempt](ci/reports.md#find-the-matching-trace).
If you already have a recording, start in Timeline.

| What you need | Start here |
| --- | --- |
| Try a recording on a machine without a USB driver | [Record a marker](#record-a-marker-without-usb) |
| Capture a failure in an application you already have open | [Start on a running key](#capture-one-application-operation) |
| Measure repeated disconnects | [Run a reconnect test](#measure-two-reconnects) |
| Repeat a sign-in with the same credential | [Save the starting state before recording](reproduction.md#prepare-a-registered-key) |

## Record a running key

The desktop starts a key with recording off. **Workbench → Events**
shows recent activity even when **Timeline** says **Not recording**.

1. Select the key in **Timeline** and choose **Start recording**.
   The recording starts with the key’s current state. Earlier events
   stay in Workbench.
2. Choose **Return to live** to answer prompts in Focus. Switch views
   as needed. The key keeps recording.
3. In **Timeline**, choose **Stop recording**. The saved session opens
   for playback and the key stays running. Click the line below
   **Recorded session** to copy the path. Close the recording to start
   another one on the same key.

Each run gets a new folder under `recordings` in the
[emulator library](library.md#where-the-files-live). To save elsewhere,
set **Report directory** in **Workbench → Tests** and start the recording
there. To capture startup itself, use [`--record`](#record-a-marker-without-usb).

## Inspect a recording in Timeline

Open **Workbench → Recordings**. **Saved recordings** lists sessions in
the library’s `recordings` folder, most recently updated first. Choose
**Open in Timeline** next to a session. Use **Refresh** to pick up new
recordings while the page is open.

For a report someone sent you or one saved elsewhere, choose **Open file…**
for `report.json` or `trace.zip`, or **Open folder…** for the session folder.
You can also paste a path and choose **Open**. Playback works with all keys
stopped and USB disconnected.

In **Timeline** (`3`), choose **Open recording** or drop the file or
session folder onto the empty view.

Choose **Play** to follow the recorded timestamps at 0.5×, 1× or 2×.
Use **Pause**, **Previous** and **Next** to inspect individual events.
Switching views pauses playback. Choose **Recorded session** in Workbench
to pick up where you left off. **Open recording** lets you replace the
current recording. **Close recording** returns to the selected key’s
Timeline if a key is running.

You can also open the recording’s `index.html` in a browser or run
`rsk-emu show-trace <directory>` in a terminal.

Selecting a marker opens the corresponding event. Narrow the view to
CTAPHID, CCID or OTP HID, or pick an applet from **All applets**.

<details>
<summary>Sources in Timeline</summary>

[![Timeline with USB, CTAPHID, CCID, OTP HID, input and session activity](../images/emulator/timeline.png)](../images/emulator/timeline.png)

</details>

An interval needs both ends of a matching exchange. Playback stops at
a gap or missing time. Check the [event details](desktop/events.md)
before drawing conclusions from an unfinished recording. Version 2
stores changes in state without a historical screen video.

The connection bar spans observations of the same USB attachment.
A gap ends the bar. Selecting a protocol keeps the other lanes visible
and limits **Previous**, **Next** and **Play** to that protocol.

Press **3** on a running key to review its recent history.
**Event view** on the right follows the selected command, reply or
input. The board highlights a requested touch and shows the result
reported by the key. **Reconstructed** uses the recorded tab or prompt
to draw a [read-only preview](desktop/events.md). Older recordings can
still identify onboarding and some confirmations through their prompt
events. The archive contains no LCD images, tap coordinates or LED pin
samples. Clear filters and choose **Follow live** for the current display.
Expand the details pane to hide the board.
**Follow live** tracks new events. **Return to live** refreshes the key and its
current prompt. Playback never sends packets or answers a prompt.

## Record a marker without USB

Work in a new directory. Launch a temporary key and start recording at
boot. Leave the loopback export unattached.

```sh
rsk-emu start --name demo --export-only --record first
rsk-emu step demo
rsk-emu stop demo
rsk-emu show-report first
```

`step` inserts a marker you can find later. `stop` finishes the recording
and stops the temporary key. The report stays on disk. In this idle run
the following fields came from `report.json`. The extract omits the
build, identifiers, timings and event array.

```json
{
  "version": 2,
  "complete": true,
  "truncated": false,
  "omitted": 0,
  "stats": {
    "counts": {"start": 1, "listening": 1, "step": 1, "stopped": 1},
    "first_failure": null,
    "open_requests": 0,
    "unmatched_ends": 0
  }
}
```

Run `rsk-emu show-trace first` to see the events in order. You should
see the marker between `listening` and `stopped`. There was no USB
client, so there are no connection or presence samples. Keep `first`
for the [one-marker replay](reproduction.md#repeat-the-marker-without-usb).

## Capture one application operation

Suppose `alice` is [connected to the sample site](first-key.md) and
already registered. Leave the site signed out. Start a recording **before**
you click **Sign in**.

```sh
rsk-emu record login --name alice
rsk-emu step alice
```

1. Click **Sign in** and select the USB key. Read `rsk-emu prompt alice`.
2. On a manual button key, run `rsk-emu touch alice` once for your
   prompt. On a display key, [answer on the screen](desktop/input.md).
3. Wait for the site to accept or reject the login. Save that result.
   Finish the recording even if the operation failed.

```sh
rsk-emu stop-recording alice
rsk-emu status alice
rsk-emu show-trace login
```

`stop-recording` prints the directory under `record`. Save that path.
The key is still running and `status.record` is now `null`. Look for
`step` and the next `GetAssertion` that required input. Match its
[response by request number](reference/events.md#read-a-sign-in).

Starting with `record` captures only the interval you choose. To
include boot and the first USB attachment, use `--record` at launch.
An operation already waiting at capture start can leave an end event
with no measured start.

## Measure two reconnects

Use a locally connected test key. Close application handles first.
Each reconnect gives the host a new attachment. The device keeps its
stored credentials. A key launched with `--export-only` or `--usbredir`
leaves attachment to the external consumer.

### In the desktop

1. Select a connected key in **Workbench** and click **Tests** in the
   sidebar. Leave **Report directory** empty to use the library or
   choose a folder with **Browse…**. Set **Cycles** to `2`,
   **Interval (ms)** to `3000` and **Time limit (seconds)** to `120`.

<details>
<summary>Recording location for trial</summary>

[![The trial key is connected. The recording directory and two reconnects with a three-second interval are ready.](../images/emulator/recording.png)](../images/emulator/recording.png)

</details>

2. Click **Start recording**, then **Run reconnect test**.
   The blue bar shows **Recording · Reconnect 1 / 2** during the pause.
   **Stop recording** is unavailable until the test stops.
   **Cancel reconnects** ends the series early.

<details>
<summary>First completed reconnect</summary>

[![One reconnect has completed. Recording remains active and the second reconnect can be cancelled.](../images/emulator/cycle-progress.png)](../images/emulator/cycle-progress.png)

</details>

3. Wait for `cycle-finished` and read `completed`. Click the recording
   path to copy it, then choose **Stop recording**. In this run the
   series took 4557 ms including the three-second interval. **Idle**
   means the reconnect test has stopped. The blue **Recording** bar
   stays visible until you finish the recording.

<details>
<summary>Two completed reconnects</summary>

[![The reconnect test is idle after two cycles. You can now stop the recording.](../images/emulator/cycles.png)](../images/emulator/cycles.png)

</details>

### In a terminal

This separate run records from startup and uses a shorter interval.
Use a fresh output directory and an unused key name.

```sh
rsk-emu start --name trial --record links
rsk-emu step trial
rsk-emu cycle trial --count 2 --interval 500 --timeout 120
rsk-emu stop-recording trial
rsk-emu stop trial
rsk-emu show-report links
```

The interval starts after a successful reconnect. The timeout covers
the whole series, including the waits. We finished recording before
stopping the key, so the final unplug falls outside the measurement.

[![Measured timeline from 379 to 1440 ms. Two reconnects of 315 and 243 ms surround a 502 ms gap.](../images/emulator/reconnect-time.svg)](../images/emulator/reconnect-time.svg)

### Read the timing samples

Open `index.html` in the new run directory. Set **Event type** to
`cycle-ready`, click **Next** and expand **Recorded fields**. Read
`ms` for the time since recording started and `elapsed_ms` for the
duration of this reconnect. In the macOS example above, the second
reconnect finished at 1440 ms and took 243 ms.

<details>
<summary>Attachment 3 in a separate Linux run</summary>

Here the second reconnect took 566 ms and finished at 2147 ms.
The first connection counts as attachment 1.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/emulator/report-dark.png">
  <img src="../images/emulator/report.png" width="1320" loading="lazy" alt="The second cycle-ready event shows attachment 3, elapsed_ms 566 and ms 2147. The summary shows three connections and two completed cycles.">
</picture>

</details>

| Field | What it measures | This Native run on macOS |
| --- | --- | --- |
| `stats.connect_ms` | Time to attach, including the first connection if recorded | 3 samples, median 246 ms |
| `stats.disconnect_ms` | Time to unplug | 2 samples, 69 and 71 ms |
| `stats.reconnect_ms` | One disconnect and connect pair, from `cycle` to `cycle-ready` | 2 samples, 315 and 243 ms |
| `cycle-finished.elapsed_ms` | Whole series, including the requested interval and scheduling | 1061 ms |
| `duration_ms` | Recording start through finish | 1449 ms |
| `stats.presence_ms` | First `waiting` or `prompt` through the matching end, including time spent waiting for a person | No samples |

`ms` is elapsed time on the recorder's monotonic clock. The recorder
rounds each elapsed measurement down to whole milliseconds. Subtracting
two row timestamps can differ by a millisecond from `elapsed_ms`.
In each timing group, read `n` before `median`, `p95` and `max`.
With two samples the median is the lower value and p95 is the higher.
Run more iterations before drawing conclusions about latency.

## Read the files

Each recording creates a new child directory. With a single run under
`links` you can pass `links` to the CLI. If you reuse the parent, pass
the specific directory printed by `stop-recording`. You can also point
the tools at its `report.json` or `trace.zip`.

```text
links/
  <run>/
    report.json
    index.html
    trace.zip
```

| File | How to use it |
| --- | --- |
| `report.json` | Parse `build`, `backend`, `transport`, `os`, `arch`, `stats` and `events`. `show-report` recalculates the summary and omits the event array. `show-trace` includes the rows |
| `index.html` | Open the self-contained viewer offline. Filter by event type, cycle or request ID. **Previous**, **Next** and the slider move through the filtered rows. **Before** and **After** show the observed state around the selection |
| `trace.zip` | Contains the same JSON and HTML plus `manifest.json`. Use **Open recording** in the desktop to inspect a directory, JSON file or ZIP read-only |

In **Search**, enter an operation or use `#` followed by a sequence
number to find the event and related requests. Use **First failure**
when available. **Clear filters** returns to the full list and keeps
the selected event. Open **Event counts and timing** to check how
many samples contributed to each measurement.

Wait until recording finishes before copying the files. A recording
can have a directory and an initial report while still active. The
`stopped` row marks the end of the recording even when the owner stays
alive.

### Decide whether the evidence is usable

- Check `complete` and `truncated` separately. `complete:false` can
  mean the recorder is still running or never finished normally.
  Inspect the owner and [recover after an interruption](recovery.md).
- Read `omitted`. A recording holds up to **4096 rows** including the
  terminal row. The viewer warns when events are missing. In the example
  below, the recording retained 4091 of 4100 markers. Ten events in total
  are missing. The viewer shows **Unavailable**
  when it cannot reconstruct a state. `follow` refuses a truncated history.
- Check `stats.open_requests` and `unmatched_ends` before using presence
  timings. An unanswered request and an answer whose start predates the
  capture both lack a complete duration.
- Check `stats.first_failure` for a recorded connection, restore,
  reconnect or session failure. It can be `null` when the user denied
  a request or you cancelled a series. Check the actual outcome too.

<details>
<summary>The omitted events warning</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../images/emulator/history-cut-dark.png">
  <img src="../images/emulator/history-cut.png" width="1320" loading="lazy" alt="Ten events were omitted. The final stopped row has no observed state before or after the gap.">
</picture>

</details>

## Stop a series early

In terminal A start a fresh test. The gap between iterations gives
you time to cancel.

```sh
rsk-emu start --name trial
rsk-emu record partial --name trial
rsk-emu cycle trial --count 5 --interval 3000 --timeout 45
```

In terminal B, wait for `status.series.completed` to reach 1, then
request cancellation.

```sh
rsk-emu status trial
rsk-emu cancel-cycle trial
```

The original `cycle` command exits nonzero. In this run it stopped after
the first reconnect.

```text
rsk-emu: "cancelled": "completed 1 of 5 reconnects"
```

Check the owner, finish the recording and inspect it.

```sh
rsk-emu status trial
rsk-emu stop-recording trial
rsk-emu stop trial
rsk-emu show-report partial
```

Look for `cycle-interrupted`. The count depends on when you cancelled.
Our key was still connected and the report had `complete:true`. Only one
of the five requested reconnects had completed. For `cycle-timeout` or
`cycle-failed`, inspect the last attachment and the failed iteration
before restarting.

## What to keep private

The recorder keeps operation names, status codes, lengths, timing,
identifiers and selected state changes. It drops the raw payloads shown
in the [live inspector](desktop/events.md). The HTML embeds the report,
so review it as carefully as the JSON. Review paths, build details,
request tokens and any separate application logs before sharing excerpts.

Keep snapshots, credentials, profiles with inline PINs and the test
server's database separate. The archive alone cannot recreate an
enrolled key. [Repeat a sign-in from saved state](reproduction.md).
