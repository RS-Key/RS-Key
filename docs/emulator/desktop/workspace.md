<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# Find the right key in the desktop

Find the key by name in [Focus](../desktop.md). To review a session
someone sent you, go straight to [Timeline](../recordings.md#inspect-a-recording-in-timeline).

<div data-cases="Choose a desktop view">

| View | Shortcut | What to do | Result |
| --- | --- | --- | --- |
| Focus | `1` | Ask the [test site](../first-key.md) to register a passkey. Check the key name and site, then choose **Press BOOT**. | The prompt clears. Check the registration on the site. |
| Workbench | `2` | Open [Events](events.md) and select the request just above **Waiting for input**. | The inspector pairs that request with its reply. You can switch keys in the sidebar. |
| Timeline | `3` | Choose **Start recording** on a running key or **Open recording** to review a [saved session](../recordings.md). | Use **Previous** and **Next** to inspect events. Switch to Focus to answer a request. |

</div>

To keep a running key beside another app, choose **Board only** above
the board in **Focus** or **Workbench**, or press **B**.
The window shrinks around the upright board. The [touchscreen and
BOOT](input.md) still work. You can't rotate the board in this view.
On button keys, a request brings up **Press BOOT** and, when available,
**Deny** below the board. You can also click BOOT on the model.
On display keys, answer on the touchscreen.

Click the pin in the header to keep the board above other windows.
The pin turns blue. Click it again to unpin the window.
Move or resize the window as needed. **Board only** remembers its
position, your custom size and the pin setting across keys and restarts.

Click the expand icon in the **RS-Key Emulator** header or press **Escape**
to return to the same view. The full window returns to its previous
size and position and stays unpinned.
If the key stops while the window is open, the full interface returns.
Starting the desktop without a running key always opens the full window.
The saved pin and size apply the next time you choose **Board only**.

On Linux, the emulator uses X11 or XWayland when available. On a
Wayland-only desktop, it remembers the size. Use your window manager
to place the window or keep it on top.

Choose **Shortcuts** in the status bar or press **F1** to see all
bindings. Close the list with **Escape** before answering a prompt.
While the list is open, **Space** cannot confirm a request. If shortcuts
are off, the status bar still opens the list.

<details>
<summary>Keyboard shortcuts in an empty library</summary>

[![Keyboard shortcuts for navigation, device input and the application](../../images/emulator/shortcuts.png)](../../images/emulator/shortcuts.png)

</details>

When the desktop opens, it selects your last saved key if it is still
running, otherwise the first running key. To open a specific key
from a terminal, run `rsk-emu attach alice`. Reopening the window
leaves stopped keys stopped.

All three views work with an empty library. **Focus** shows the board
picker. **Workbench** (`2`) lets you create a key, browse the library
or open **Recordings**. In **Timeline** (`3`), drop a session folder,
`report.json` or `trace.zip` onto the empty view and choose **Play**.
Playback works with every key stopped.

With saved keys, choose **Key library** or click **0 connected**.
Select your key in **Devices** and click **Start**. The connection
count also opens a menu with **Library** and **Open recording**.

Select a board to preview it. The checkmark slides to your choice.
With **Interface animations** off, the selection changes instantly.
Drag anywhere in the left preview to turn the board. Release to keep
that angle. Double-click to return to the front. Each board starts
upright when you select it.

**New virtual key** opens the form with that board selected. You can
rotate the preview there too. Neither preview starts a key or attaches USB.

<details>
<summary>Board selection before startup</summary>

[![Focus with an empty library, three board choices and New virtual key](../../images/emulator/focus-empty.png)](../../images/emulator/focus-empty.png)

</details>

Click the key name in any live view to switch keys.
The **Workbench** sidebar and the connection count in the footer
also open the key list. In **Focus**, **+N** opens the keys that do not
fit beside the active key. The count tracks USB connections. A running
key with USB disconnected still gives you access to the full menu.
**New key** opens a separate creation form.

Choose a section in the Workbench sidebar to open it on the right.
The sidebar stays visible, so you can switch directly between sections.
Choose **Back to board**, click the running key or press **Escape** to
return to the board. If a confirmation is open, **Escape** closes it first.
Turn off **Interface animations** to move the sidebar highlight and
the underline in **Library** instantly.

| Section | What you can do |
| --- | --- |
| **Key settings** | Check the key’s interfaces and firmware or change its button board and LED settings |
| **Events** | [Inspect requests and replies](events.md). The count shows how many events the key retains |
| **Tests** | Start a recording, choose a report directory or run a reconnect test |
| **Recordings** | [Open a saved or shared recording](../recordings.md#inspect-a-recording-in-timeline) for playback in Timeline |
| **Library** | Expand a [device, snapshot or profile](../library.md) to preview the board and choose an action |

**Key settings**, **Events** and **Tests** use the last running key you selected.
Hover over an item to see the key name. Selecting a stopped key in
**Library** leaves that choice unchanged. With all keys stopped, those
three items stay visible but disabled. You can still browse **Recordings**
and **Library**. **Back to Workbench** returns to the empty workspace.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/emulator/focus-button-dark.webp">
  <img src="../../images/emulator/focus-button-light.webp" width="1440" height="900" loading="lazy" alt="Focus shows the BOOT button and a pending MakeCredential request.">
</picture>

<details>
<summary>Button prompt and key selectors in Focus</summary>

[![Focus shows a live button key with a pending request and two key selectors](../../images/emulator/focus-button.png)](../../images/emulator/focus-button.png)

</details>

Use **Settings** for desktop preferences. Use **Key settings** for the
selected device, including its USB interfaces, firmware and board.

| Settings tab | What it changes |
| --- | --- |
| Appearance | Window theme, interface animations, event row spacing, dot grid, zoom and screen-only view |
| Controls | Keyboard shortcuts and the duration of a free button hold |
| New key defaults | Initial view, backend, button model and whether to keep new keys |
| USB/IP | **Open** the host diagnostics and connection test |
| Font licenses | Read the licenses for the bundled fonts |

<details>
<summary>Appearance settings</summary>

[![Appearance settings for the emulator window](../../images/emulator/desktop-settings.png)](../../images/emulator/desktop-settings.png)

</details>

Choose **Apply settings** to keep changes in `desktop.toml` in the
emulator data directory.

Click the sun or moon in the status bar or press **T** to change the
window theme. The new colors spread out from the button. Turn off
**Interface animations** or enable reduced motion in your operating
system to switch instantly. The key's display keeps its own theme.

To change the panel theme, tap **Settings → Display → Theme** on the
key's touchscreen. The firmware saves that choice with the key. A fresh
key starts in dark mode. The desktop and the SDK see the same RGB565
pixels.

You can also open **USB/IP diagnostics** from Workbench. Choose a
backend for a temporary connection test. Enable **Check PC/SC** to
include card discovery. Run the check on the current host. The tabs
for other operating systems show setup instructions. **Copy command**
copies the equivalent terminal command. Export-only keys can have
an external USB connection even when the host has no local client.

When the local USB/IP client is unavailable, the desktop turns on
**Export only** for new keys and keys started from **Library**.
The new key form shows why the switch is on. The running key listens
on loopback until a USB/IP client connects. In a terminal, pass
`--export-only` to request the same mode.

## Choose where the next registration will live

**Temporary key** is on by default below **Key name**. The clock and
**Temporary** label in Focus, Workbench, Timeline and Board only mean
that stopping this key deletes its credentials. When you close the window
you can [keep temporary keys running or stop them](#leave-the-key-running-or-stop-it).

To change the default, open **Settings → New key defaults**.
If you set a **Store** directory under **State & build**, the key keeps
its state in that folder. Clear **Store** to use the switch again.

<details>
<summary>Board selection in a narrow window</summary>

[![New key at 940 by 660 with the three board choices and launch button visible](../../images/emulator/narrow.png)](../../images/emulator/narrow.png)

</details>

| You want to… | In **New key** | When you stop |
| --- | --- | --- |
| Try a site once | Leave **Temporary key** on under **Device** and **Store** empty under **State & build**. Choose **Start temporary key** | The temporary key disappears |
| Sign in again tomorrow | Name the key `alice`, turn off **Device → Temporary key** and choose **Create and start** | The saved key keeps its credentials |
| Prepare a device before attaching it | Turn off **Temporary key** and choose **Create** | The new key appears stopped in **Library** |

For the [first sign-in](../first-key.md), choose **RP2350-One** and
**Native** on the **Device** tab. Leave automatic confirmation off
in **Input & USB**. The **State & build** tab has the snapshot,
storage and secrets fields. If the profile needs a new set of
features, the desktop [builds it automatically](../builds.md#in-the-desktop)
from the bundled sources and reuses it next time. Expand **Device version &
build** to select a different source or a specific cached build.

If creation succeeded but connection failed, open
[**Library → Devices**](../../images/emulator/library.png) and look for the
stopped key. Check the USB client, then retry **Start** on that device.
Creating a second blank key would leave your credentials on the first.

## Work with two keys

Keep the [local USB key](../first-key.md#open-a-key) named `alice`
running. Start a temporary second key from a terminal.

```sh
rsk-emu start --name observer --export-only
```

Select **Workbench**. Leave its export unattached. Ask the [local site](../first-key.md)
to register a credential on `alice`. You should now see two rows but
only one connection.

<details>
<summary>Two waiting keys in Workbench</summary>

[![Workbench with two simultaneous prompts. The button key is selected.](../../images/emulator/workspace.png)](../../images/emulator/workspace.png)

</details>

This capture uses two temporary keys named `button-lab` and `touch-lab`.
Both have pending input. In the exercise with `alice` and `observer`,
only `alice` has a consumer.

1. **Virtual keys** shows each board and its backend. The bottom of
   the sidebar shows a window for Native or a chip for Picoem.
   The footer counts USB connections across all keys.
2. **Header** shows which key receives your next action. Click
   `observer`. **Export only** means it is waiting for a USB/IP client.
   It has its own event stream.
3. Switch back to `alice`. Check the selected key and the request
   in **Events** before you [answer](input.md) below the board.
   Each key remembers its tab and selection.

If you started the extra key for this exercise, stop it with
`rsk-emu stop observer`. This leaves `alice` running.

## Find the detail you need

| Question | Where to look |
| --- | --- |
| What does the key need from me? | **Focus** and **Workbench** show the button or firmware screen. Use **Back to board** to return from a section |
| What did the browser send? | Choose [**Events**](events.md) in the Workbench sidebar and select a row in the event stream |
| Which build and USB interface opened? | In **Key settings**, find **Device & build**. Expand **Device details** for the session and USB endpoints or **Build details** for features and hashes. Click a value to copy its full text |
| How do I keep a failure for later? | Choose [**Start recording**](../recordings.md#record-a-running-key) before reproducing it. **Stop recording** opens the saved session in Timeline |
| Can I repeat a disconnect? | Start or cancel a reconnect series in **Tests**. Check the application after each new attachment |
| Why is input disabled? | Check **Actions** for a [controller or paused test](handoff.md). For a display, also check whether the screen is asleep |
| Where are copies and snapshots? | Open [**Library**](../library.md). Check the device ID before copying, renaming or deleting a saved key |

## Leave the key running or stop it

When you close the window, including **Board only**, the desktop lists
the running temporary keys. One choice applies to every key shown.

- **Keep in background** closes the window and leaves the keys and their
  USB connections running. Reopen `rsk-emu` and choose a key under
  **Temporary keys** in Workbench, or run `rsk-emu attach alice`.
- **Stop and delete** (or **Stop and delete all**) disconnects the listed
  keys and deletes their temporary state, including credentials. If a
  stop fails, the window stays open and shows which key needs attention.
- **Cancel** or **Escape** returns to the current view.

Saved devices and keys with an explicit **Store** directory keep running.
To stop just one key, cancel the dialog and use **Actions → Stop** on
that key. In **Board only**, press **Escape** again to show **Actions**.
After a crash, see [temporary state cleanup](../recovery.md#temporary-state-cleanup).

Open **Actions** with the **…** button in the Workbench header or
beside **Inspect events** in Focus. For a local attachment, use
**Disconnect** to simulate removal and **Connect** to attach again.
For an export-only key, disconnect and reconnect the external USB/IP
client instead.

<details>
<summary>The Actions menu on a running key</summary>

[![Connected Native key in Workbench with the actions menu open beside Restart. Stop is the last item.](../../images/emulator/connected.png)](../../images/emulator/connected.png)

</details>

On Picoem, **Actions → Enter BOOTSEL** switches USB/IP to
[PICOBOOT and mass storage](../backends.md#use-picotool-with-picoem).
**Restart** boots virtual flash from BOOTSEL or restarts the worker
when the firmware is running. After switching USB modes,
[reopen the USB handles](../connections.md#compare-a-local-detach-and-reconnect).
On a temporary key, **Actions → Restore initial state** discards your
changes and starts over.

To finish, choose **Actions → Stop**. Check the name **and** the storage
warning before confirming. This last screenshot is from a separate run
with a **temporary** `alice`. Choose **Cancel** if you still need it.

<details>
<summary>The warning before stopping a temporary key</summary>

[![Stop confirmation for temporary alice warns that its state will be deleted and offers Cancel or Stop](../../images/emulator/stop-check.png)](../../images/emulator/stop-check.png)

</details>

A saved key's dialog says its store will remain on disk. After stopping,
look under **Saved keys** for **Stopped**. Start that same device next
time to reuse its passkeys.
