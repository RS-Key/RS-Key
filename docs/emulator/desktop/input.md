<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Copyright (C) 2026 RS-Key contributors -->

# Answer a prompt

Select the key in **Focus** or the [Workbench sidebar](workspace.md#work-with-two-keys).
If the board ignores your input, check for **Return to live**.
**Timeline** previews are read-only.

<div data-cases="What does the key show?">

| View | Prompt | Action | Check |
| --- | --- | --- | --- |
| Button | `MakeCredential` | Confirm the site in **Inspect request**, then use **Press BOOT** or [answer from the CLI](../control.md#answer-a-browser-request). | Check the site for **registered**. An idle key has no pending touch. |
| Touch LCD | `Sign in?` | Check the site on the display. Keep your finger on **Hold to approve** until it responds, or tap **Deny**. | Follow any [PIN prompt](../verification.md#verify-on-the-display) on the live screen. A menu unlock alone does not verify a sign-in. |
| Playback | **Reconstructed** | Choose **Return to live** and check the selected key. | Read the current prompt again. The request in the recording may have already ended. |

</div>

All three boards start upright, facing you. Drag the case or the
background to turn a board. It stops as soon as you let go. A gesture
that starts on the touchscreen or **BOOT** stays with the key.

To drag from anywhere on the board, choose **Rotate** or press **R**.
Once you enter rotation mode, input to the key is locked. Choose
**Lock** or press **Escape** to return to the front and resume input.
The board stays fixed even if you drag the case or background.
Choose **Rotate** or press **R** to turn it again.

The **…** beside **Rotate** opens **Board view**, where you can change
the zoom or select **Back**. On the Touch LCD, **Back** shows the ribbon
cables and connector labels. The live image stays on the front as you
turn the board. Choose **Board view → Front** to resume input.

In **Settings → Appearance**, turn off **Interface animations** to
stop interface transitions. The desktop still shows LED changes and
the frames the firmware draws on the display. The app checks the
system's reduced motion preference when the window gains focus.

## Button

Open the [local site](../first-key.md). During registration, look for
`MakeCredential` and the highlighted **BOOT** button. After you register,
choose **Sign in**. The next prompt belongs to `GetAssertion`.
Compare both with the [idle workspace](../first-key.md#open-a-key).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/emulator/focus-button-dark.webp">
  <img src="../../images/emulator/focus-button-light.webp" width="1440" height="900" loading="lazy" alt="Focus shows the BOOT button and a pending MakeCredential request.">
</picture>

<details>
<summary>Button prompt and key selectors in Focus</summary>

[![Focus with a pending GetAssertion on a button key and the Press BOOT and Deny controls](../../images/emulator/focus-button.png)](../../images/emulator/focus-button.png)

</details>

The selected key here is named `button-lab`. Check the key name first
if more than one key is waiting. Choose **Inspect request** to check
the operation and relying party.

To confirm, click the outlined BOOT switch or choose **Press BOOT**.
For the **Space** shortcut, enable shortcuts and keep the live board
visible in **Focus**, **Workbench** or **Board only**.
In **Board only**, the response buttons appear below the board for
the current request. Press **Escape** to inspect the request in the
full window. In **Events**, use the button in the request banner.
From **Key settings**, choose **Back to board** to answer.

Answer once and wait for the application. To test a refusal on Native,
choose **Deny** and
[follow the response](events.md#after-deny). On a Picoem button key,
cancel in the client or wait for its deadline. Run
`rsk-emu capabilities alice` to check whether `deny` is available.

| How you start the button key | What to expect |
| --- | --- |
| Default, manual presence | The key waits for an answer when the client requests presence |
| **Confirm presence automatically** or `--auto` | The owner answers button requests automatically. Use manual presence to test a refusal |
| `--auto --auto-touch-ms 500` | The owner waits half a second before answering. The firmware deadline keeps running |
| **Enable physical button gestures** or `--free-button` | You can click or hold the idle button, even without a prompt |

If the application signed in before you could answer, [check the
build and presence setting](../backends.md#check-a-button-build-before-testing-refusal).
**User present** (UP) means the authenticator accepted presence.
An automatic answer can set it. **User verified** (UV) records a
separate verification. A touch alone need not set UV. Check the
[signed result](../verification.md) at the site.

On a Native button key with automatic presence, send a CTAP reset
within ten seconds of startup. A later reset returns
`CTAP2_ERR_NOT_ALLOWED` (`0x30`). A display key asks you to confirm
the reset on screen.

## Click, double-click and hold

The desktop enables gestures by default on button keys with manual
confirmation. To turn them off, clear **Enable physical button gestures**
in **New key → Input & USB**. The CLI requires `--free-button`.
Use an unused name and a local USB connection.

```sh
rsk-emu start --name alice --free-button
```

Choose **Timeline → Start recording** before the first gesture.
In **Focus** or **Workbench**, try **Click BOOT** or **Hold**.
A presence request replaces these controls with the prompt. For a
precise interval between clicks or a specific hold time, use the CLI.

```sh
rsk-emu button click --name alice
rsk-emu button click --name alice --count 2 --interval 200
rsk-emu button hold --name alice --duration 1500
```

Choose **Timeline → Stop recording**. Each press and release produces two
**Button** rows. Select the last row to see `down` change from
`true` to `false` in **Event details → Fields**.

<details>
<summary>Button events for the final hold</summary>

[![Timeline with eight Button rows and the release of the final hold selected](../../images/emulator/gestures.png)](../../images/emulator/gestures.png)

</details>

The three commands above produced four pairs of rows on `button-lab`.
The last press started at **00:04.374** and ended at **00:05.881**.
That gives 1,507 ms for a requested 1,500 ms. Other traffic changes the
event numbers, so use the timestamps of your own pair.

If the terminal shows only the press, fetch the next page with
`rsk-emu events alice --after 32`. Replace `32` with the
[last sequence number you received](../reference/events.md#subscribe-before-triggering-the-application).

Duration and interval use milliseconds. Native measures host time.
Picoem counts a pulse on the virtual board clock and waits between
pulses on the host. A delivered gesture only confirms button activity.
Check the response in your application too.

If `button click` reports `key is disconnected`, check for an attached
USB consumer. A listening export alone is insufficient. Stop the
practice key with `rsk-emu stop alice`.

## Button board and LED

On a waiting key you can press the highlighted BOOT switch on the
model. **Space** answers a matching presence request on the selected
button key when shortcuts are enabled and the desktop has focus.
Between requests, click BOOT on the model to send a short press if
gestures are enabled.

Choose **Board view → Token2 Pico** for the narrow board with a
white indicator. The back identifies the white LED on GPIO25 and
the RGB LED on GPIO22. **RP2350-One** has a color indicator.
On either model, click **BOOT** on the left. The right switch
(**MODE** or **RESET**) has no action in the emulator.
Choosing a model changes the artwork only.

On the RP2350-One, use the rear view to inspect the solder pads.
The right column runs from GND at the top through GPIO25 to GPIO17.
The three debug pads read CLK, GND and DIO from left to right.
The edge pin numbers are on the front.

<details>
<summary>The same request during rotation and after Lock</summary>

While you rotate the board, **Input locked** replaces the prompt.
Pressing **Space** has no effect.

[![Token2 Pico tilted with input locked](../../images/emulator/token2-rotate.png)](../../images/emulator/token2-rotate.png)

Choose **Lock** or press **Escape**. If the key is still waiting,
check the request again before you press **BOOT** or **Space**.

[![Token2 Pico facing forward with BOOT highlighted and Space on the confirmation button](../../images/emulator/token2-locked.png)](../../images/emulator/token2-locked.png)

</details>

**LED** previews Idle, Processing, Touch and Boot for this session.
The preview uses desktop observations and does not read the LED pin.
Touch reserves a color and has a minimum brightness of 8. To set
idle brightness on a new key, use **Device profile → Apps & LED**
with CCID enabled.

<details>
<summary>The LED preview on RP2350-One</summary>

[![Touch preview on RP2350-One with a reserved color, brightness and effect](../../images/emulator/board-led.png)](../../images/emulator/board-led.png)

</details>

## Touchscreen

Choose **Touch LCD 2.8″** in **New key → Device**. The preview shows
the firmware splash until the first complete, interactive frame. What you see in
**Focus** or **Workbench** is the 240 × 320 firmware
framebuffer. Select **Screen only** to hide the housing. The desktop maps
each touch to a pixel in the displayed frame and sends it on pointer down.
Keep the pointer inside the screen to hold that point. Leaving the screen,
switching keys or losing focus ends the hold. A tap already sent to the
key can still take effect.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../images/emulator/focus-screen-dark.webp">
  <img src="../../images/emulator/focus-screen-light.webp" width="1440" height="900" loading="lazy" alt="A sign-in request in Focus on the Touch LCD. Check the site before holding to approve.">
</picture>

<details>
<summary>The live firmware frame in Focus</summary>

[![Focus with a live firmware screen](../../images/emulator/focus-display.png)](../../images/emulator/focus-display.png)

</details>

<div class="panels">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../images/display-onboard.png">
    <img src="../../images/light/display-onboard.png" width="240" height="320" alt="Protect device menus offers Set device PIN or Continue without PIN" loading="lazy">
  </picture>
</div>

**First boot.** Choose **Continue without PIN** for a disposable demo.
If you set a device PIN, use **Unlock menus** to browse the key. Once USB
is ready, FIDO requests work while the menus are locked. The FIDO PIN
is separate.

**Permissions.** If the client requests a token, check the permissions.
Tap **Allow** for a sign-in request alone. Other permissions require a
hold. The key asks you to confirm the sign-in separately.

<details>
<summary>Registration prompt for alex</summary>

[![Add passkey for alex at demo.example with Cancel and Save on the display](../../images/emulator/screen-save.png)](../../images/emulator/screen-save.png)

</details>

**Registration.** Check the domain and account, then tap **Save**
once. This example uses `alex` at `demo.example` over an external
USB/IP connection. Your local site will show its own domain. Wait
for registration to finish before starting a sign-in.

<details>
<summary>Sign-in prompt for alex</summary>

[![Sign-in for alex at demo.example with Deny and Hold to approve](../../images/emulator/screen-hold.png)](../../images/emulator/screen-hold.png)

</details>

**Sign-in.** Check the domain again. Keep the pointer down on
**Hold to approve** for the required time, then lift. The desktop renews a held contact
for up to ten seconds while the same prompt remains active.
Follow the fill on the button. Lifting early or sliding off the button
cancels the hold. A completed hold cannot carry over to another prompt.
Wait for the next screen before tapping again.

## Distinguish a sleeping panel from a lost connection

A black screen can still belong to a connected key. In **Focus**,
check the state under the key name. Here **External USB** and
**Ready for requests** show that the client is still attached.
**USB client unavailable** in the footer refers to this computer's
local USB/IP client. The key can still serve an external client.

<details>
<summary>Connected key with the backlight off</summary>

[![Focus shows a dark display alongside External USB and Ready for requests](../../images/emulator/sleeping.png)](../../images/emulator/sleeping.png)

</details>

Open **…** beside **Inspect events** and choose **Wake** once.
In a wide Workbench, **Wake** is visible in the toolbar.
From a terminal, substitute your key name for `display-lab` and
check `sleeping` before sending a pulse.

```sh
rsk-emu panel display-lab
# Only if sleeping is "true"
rsk-emu wake display-lab
rsk-emu panel display-lab
```

<details>
<summary>The same panel after one wake pulse</summary>

[![The same display shows Ready and USB connected after one wake pulse](../../images/emulator/after-wake.png)](../../images/emulator/after-wake.png)

</details>

On Native, `sleeping` changed from `"true"` to `"false"` and
`backlight` from `"0"` to `"255"`. A second pulse puts the lit
display back to sleep. In scripts, compare `sleeping` as a string.
Python treats even `"false"` as truthy. Wait for the boolean
`input_ready` to be `true` before sending a touch.

If the screen is lit but USB is unavailable, [check onboarding](../troubleshooting.md).
After a disconnect, new prompt or takeover, [read the current prompt
again](../sdk/input.md) before sending input.
