## 2.2.4

- When Windows denies the built-in CPU reader access, use **Overview → Enable CPU monitoring** without going through setup. Windows approval applies only to the reader for this Companion session. The desktop app and SteamVR stay unelevated; no approval prompt is triggered on launch.

## 2.2.3

- Under **Desktop → Startup and shutdown → Start in system tray**, enable **Only when SteamVR launches Companion** to keep manual, Windows and update launches visible. Existing preferences and the SteamVR shutdown setting are unchanged.

## 2.2.2

- When **Start with SteamVR** is enabled, Companion now exits when SteamVR closes, even if you opened Companion yourself or left it in the tray. With that setting off, Companion stays open.

## 2.2.1

- Start in system tray no longer shows the desktop window while restoring saved window placement. The saved size and position apply when the window is restored from the tray.
- When SteamVR starts Companion automatically, wait for an active headset or for the dashboard to close with tracking available before playing the welcome intro. Replay and manual startup retain their previous behavior.

## 2.2.0

- Open the full Companion settings panel in the SteamVR dashboard, with controller input and three VR-only panel sizes. Turn it on under **Desktop → SteamVR dashboard**.
- Play or replay a sharp, headset-following version of the Companion startup logo and welcome message. Startup playback can be skipped independently.
- Optionally start Companion with SteamVR, or start in the Windows system tray. Neither setting is enabled by default, and Windows startup is unchanged.
- Keep active VR controls responsive while the desktop window is minimized or hidden to tray. Refract itself is still needed to display live Refract notifications.

## 2.1.37

- Preview Headset only, Headset + controllers or Full body battery alerts before applying. Keep your thresholds or explicitly reset the included groups.
- Send a guided headset test, review the transport result and confirm what you saw. Run another test clears the result and waits for a new send.

## 2.1.36

- Find missed Companion messages under Notifications → Notification history. Filter local simulations, manual messages and automatic alerts by text, severity, source and date. Copy or export matches and manage retention locally.
- Update Last keeps one entry with its creation time and edit count. An acknowledgement confirms a reply from Refract only.
- Update the Windows tray dependencies and remove the unused Linux GTK chain including glib 0.18.5. Add CodeQL and dependency checks. Keep both signed EXE delivery and ZIP compatibility.

## 2.1.35

Download Refract-Companion.exe directly. The extra ZIP supports automatic upgrades from 2.1.34 during this transition. Subsequent checks select the executable by exact name and verify its signature, digest and version. The Windows release build remaps compiler paths. Publication now checks the source and application for accidental personal data.

## 2.1.34

Fix the version-specific GitHub ZIP download URL. Through 2.1.33, install the latest ZIP once.

## 2.1.33

Updates now use the same portable ZIP you download from GitHub. Companion checks the signature and removes its temporary backup after a successful restart.

From 2.1.32 or earlier, exit and replace the app from the ZIP once.

## 2.1.32

Companion is now public on GitHub. Updates come directly from signed GitHub Releases. Open About to browse the code, suggest a feature or report an issue.

## 2.1.31

Fresh official manifest URLs per request. Added version details, signed mirror fallback after release download errors and migration of the one temporary v2.1.30 test URL. Added public release and verification workflows.

## 2.1.30

2.1.30 adds GitHub Releases alongside the existing main branch feed. New installations check automatically. Added an animated desktop update prompt, measured download progress, verified release notes, Update now, Remind me later, retained executable backups, startup acknowledgement, early failure recovery and an animated welcome after upgrading.

## 2.1.29

Fixed legacy TLS negotiation in the Windows release reader. Added direct GitHub feed selection and separate errors for DNS, TLS, certificates, HTTP, missing data, signature, checksum and local access.

## 2.1.28

Added percentage/GiB display for both memory cards and graphs. Preserved percentage history and exports. Added independent battery filters with legacy defaults, changed CPU setup Close to a standard button, and added opt-in signed release checks, download and restart in About.

## 2.1.27

The header now switches notification delivery across dashboard pages. Desktop feedback slides and fades in and out. The temperature cooldown hint explains independent timers with a shared duration.

## 2.1.26

The eight-step tour now opens an interactive local VR notification demonstration on the way from Appearance to Notifications. No headset or live connection is needed.

## 2.1.25 | Sharing and reliability
- Added a final tour review, pending Save changes action and clearer optional setup guidance. Grouped advanced settings transfer separately.
- Confirm and save imported or reset preferences before switching runtime controls. Isolated tray saves from pending edits.
- Separated CPU and GPU warning timers. Retry failed battery delivery on a later scan. Handle WebSocket ping before acknowledgement.
- Clarified startup registration and tray availability. Check for tray support before running hidden phases and unexpected files before deleting reports.

# 2.1.24 | Two CPU setup guides
Replaced the single HWiNFO64 walkthrough with two animated CPU setup guides. Added driver-aware steps, reader-only permission guidance, separate source verification, and Back and Switch guide navigation.

# 2.1.23 | Optional CPU reader permission
Added session-only CPU reader elevation in Overview when standard PawnIO access is denied. Includes pending, cancellation, fallback and return-to-standard controls. The dashboard keeps its original access level.

# 2.1.22 | CPU access diagnostics
Added CPU reader privilege, PawnIO version, Windows device status and access diagnostics, plus CPU sensor names and raw readings. Copy diagnostics is available in CPU setup. Added retry feedback and a longer initialisation timeout.

# 2.1.21 | LibreHardwareMonitor
Bundled LibreHardwareMonitor 0.9.6 for CPU temperature and package power. Added per-reading fallback, source labels, a driver link, retry and helper shutdown. No driver bundled or installed.

# 2.1.20 | Preview and CPU walkthrough
Both preview sliders share the dashboard track and thumb colours. CPU sensor setup now has a guided animated walkthrough with live readings and a conditional completion page.

# 2.1.19 | CPU sensors
Added Windows CPU thermal zone and energy meter probes, automatic HWiNFO fallback per reading, live source labels and guided setup in Overview. No new runtime dependency or driver.

# 2.1.18 | VR overlay preview
Added a local in-game overlay simulation to Notifications with draft preview, sample alerts, two landscapes, drag placement, scaling and timed playback. Updated guided setup.

# 2.1.17 | Guided tour
Updated all eight steps and preview page labels. Isolated message, temperature and battery setup. Kept the Appearance preview on its step and aligned tip buttons with Back and Skip tour.

# 2.1.16 | Metric buttons
Appearance metric cards use a consistent outline, corner radius and centred type with animated colour changes, hover and press feedback.

# 2.1.15 | Responsive dashboard
- Appearance groups interface and chart settings on wide windows. Metric buttons share a responsive grid with a selection count and Show all.
- Separate Save and Reset rows and a full-width preferences transfer editor.
- Desktop groups background status, minimise, hide and Windows startup. About explains saved files and includes guided setup.
- Chart previews use the available history width. Additional context in Notifications, Diagnostics and the tour.

# Refract Companion 2.1.14 | 13 December 2026

Overview > All graphs displays all four sensor charts. Click a preview or its
tab for a larger view. The last graph choice is remembered automatically.
Appearance > Compact layout puts up to four charts in a row. Save preferences
to keep the layout. Narrow windows use fewer columns.

Export sensor CSV and Clear graph history are now under the Overview charts.
These controls use the current sensor samples only. Diagnostics retains saved
benchmark runs for the Companion process. Desktop covers tray and startup.
About > Local data > Open local data folder opens the settings directory.
# Refract Companion 2.1.13 | 13 December 2026

Skip tour and Show all steps sit side by side. Both have a stable outline,
a smooth accent highlight, a hand cursor and a pressed fill. The right button
becomes Let's get started when all steps are visible. Back and Skip tour use
the same secondary style during the tour.
# Refract Companion 2.1.12 | 13 December 2026

Skip tour now has an outlined button on the preview and every tour step.
Hover for a subtle lift, accent glow and hand cursor. Pressing the button
fills it with the accent colour. Keyboard focus also highlights the button.
# Refract Companion 2.1.11 | 13 December 2026

The existing first welcome now leads into an animated eight-step preview.
Select Show all steps to reveal the whole list immediately, then choose
Let's get started when ready. Skip tour goes straight to Overview.
Returning users can open the preview from About > Replay welcome tour.
# Refract Companion 2.1.10 | 13 December 2026

Save & finish now draws an animated tick and a short burst of light, confirms
your settings were saved and fades into Overview. Click or press Escape to
dismiss it. Replay from About. Skipping the tour skips the animation too.
# Refract Companion 2.1.9 | 13 December 2026

The first welcome now lasts about 3 seconds and the returning welcome about 2.4 seconds.
Click or press Escape to skip. Switching sections or using Next and Back in the tour
fades in the new content with a gentle upward slide over 240 ms. About lets you
replay the tour. Existing tour completion and saved settings are preserved.
# Refract Companion 2.1.8 | 13 December 2026

On first use of this version, the welcome animation opens an eight-step tour.
Use the actual settings below the guide. Hover or click Tip for more details.
Choose Save & finish to keep your edits. Skip tour dismisses the guide without
saving extra edits. Switches marked as automatic save immediately.
About > Replay welcome tour opens it again. Closing mid-tour without finishing
or skipping leaves it available on the next launch. After completion or skip,
the app plays a shorter welcome on startup. Click or press Escape to skip the animation.
# Refract Companion 2.1.7 | 13 December 2026

Refract Companion.exe is the only file in the x64 app ZIP. Extract and launch it.
Live transport and temperature alerts default to off. Each switch saves automatically.
Save alert preferences also stores both switches and current thresholds.
Normal window bounds and maximised mode persist in window.json alongside theme.json.
If Windows startup was enabled for the old name, re-enable it from Desktop.
CPU temperature and power still require HWiNFO shared memory. CPU load and RAM do not.
# Refract Companion 2.1.6 | 13 December 2026

Hover over any navigation icon to expand the menu. The labels fade in beside
the fixed icons. Click an icon or its label to change pages. Moving between
rows keeps the menu open. Move outside the menu to collapse it.

The expanded panel overlays the content so graphs and controls stay in place.
It follows the selected theme and accent colour. No settings changes are needed.

# Refract Companion 2.1.5 | 13 December 2026

- Run Full Benchmark from Overview or use Diagnostics for separate phases, duration, progress and cancellation. Each phase settles for five seconds. The default full run takes about 130 seconds.
- Identify the tagged dashboard and validate Win32 visibility, minimisation and tray intent. The former PowerShell handle check could select an untitled helper after minimisation or tray hide.
- Save local CSV, text and JSON reports. Compare saved versions, copy a summary, export a separate copy or confirm deletion of a selected run.
- Preserve normal monitoring, settings, notification transport, independent battery thresholds and restoration, and the patched eframe event loop.
- See DEVELOPMENT.md for regression requirements and VALIDATION.md for the Windows tray testing limitation.

# Refract Companion 2.1.4 | 13 December 2026

Low battery edits now preserve your chosen Critical setting for each device group.
At Low 60% and Critical 15%, reducing Low to 30% keeps Critical at 15%.
At Low 5%, the active Critical threshold is 4%. Raising Low to 16% or more
restores 15%, even after saving and restarting. Changing Critical to another
valid value replaces the remembered preference. The slider uses a fixed scale.
If an older version already saved a reduced value, set your preferred value once.

# Refract Companion 2.1.3 | 13 December 2026

Open Notifications and scroll to VR batteries. Set Low battery and Critical battery
separately for Headset, Controllers and Trackers. Select Save alert preferences.
Both controllers share one pair of thresholds. All trackers share another pair.
Each device keeps its own alert history. Critical must be lower than Low.
Lowering Low below the current critical threshold also lowers Critical in that group.

Existing shared percentages carry over to all three groups. Fresh settings use
20% low and 10% critical. Enable Monitor batteries for readings and live transport
for in-headset alerts. The polling interval remains 15 seconds.

Refract Companion 2.1.2 | 13 December 2026

Notifications > Monitor batteries now includes the headset, controllers and trackers.
Save alert preferences to keep monitoring enabled. Allow 15 seconds for a refresh.
SteamVR must provide a valid battery percentage for each device. If the charging
state is unknown, the percentage is shown but warnings are suppressed for that
device. Enable live transport each session for VR warnings.

# Refract Companion 2.1.1 | 13 December 2026

## Desktop

- Scoped slider styles give all 11 controls contrasting rails, accent fills and outlined handles. The rest of the palette remains unchanged.
- Desktop feedback appears inside the Companion window on all pages. Up to three messages stay visible for four seconds (seven on failure). Repeated slider edits coalesce. These are not Windows Action Centre notifications and never go to VR.
- Saving and exporting use the current temperature thresholds. Existing 2.1.0 settings load with battery monitoring off. Keep a backup of theme.json before downgrading.

## Refract transport

Reviewed Notifications API Beta, saved 11 December 2026, https://refract.bun.uy/docs/notifications-api/
The documented update is a new message containing the previous ACK id. Version 2.1.0 already included that field, but closed the socket after each ACK, allowed stale IDs and let temperature ACKs overwrite the manual target. None of those observations proves the cause of the reported duplicate.

The manual socket now stays open for updates. Only the last manual ACK is eligible. Switching modes, expiry, a failed exchange or a new manual send clears the target. The local deadline counts from dispatch, using the duration of the latest request. Update never retries as a fresh send. Choose a long duration when testing.

Refract controls rendering and actual lifetime. The beta documentation does not guarantee same-socket behaviour, describe expired IDs or offer confirmation of visual replacement. If a matching ACK still produces two visible cards, capture the timing, ID and Refract verbose log for its developer. Check for XSOverlay port conflicts.

## Temporary OpenVR integration

Notifications > Monitor batteries enables local polling. Save alert preferences to persist it. Live transport must also be enabled each session for headset warnings. Temperature alerts are independent. Turn monitoring off and save when switching to native alerts.

Windows x64 uses the registered SteamVR runtime's bin/win64/openvr_api.dll and FnTable:IVRSystem_022 in background mode. No DLL download or driver installation required. See Valve openvr.h revision 4c85abcb7f7f1f02adaf3812018c99fc593bc341. Every 15 seconds the worker opens a background session, checks connected controllers and generic trackers and releases it. Devices need valid charge and charging properties. Missing readings are skipped. Tracking uses serial number internally or device slot as fallback, which may change after reconnect.

Low and critical defaults are 20% and 10%. Critical must be lower. Simultaneous crossings share a message at the highest severity. Each level is attempted once per discharge, including on transport failure, to avoid duplicate delivery after lost ACKs. Recovery requires three points above a threshold, so settings above 97% cannot rearm that level by charge alone. State expires after 30 minutes without eligible readings or at restart. Charging suppresses delivery. A busy transport defers evaluation until another poll.

## Verification

Windows x64 MSVC, Rust stable. All 19 automated tests passed. The release build used Cargo.lock. See TESTING.md for remaining checks. No live headset result is implied.














