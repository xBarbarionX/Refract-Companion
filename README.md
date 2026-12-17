# Refract Companion

A portable Windows dashboard for monitoring your PC and VR batteries while you play. Preview notifications on your desktop, then send them to your headset through Refract.

**[Download for Windows x64](https://github.com/xBarbarionX/Refract-Companion/releases/latest/download/Refract-Companion.exe)** · [Release notes](https://github.com/xBarbarionX/Refract-Companion/releases/latest) · [Report a problem](https://github.com/xBarbarionX/Refract-Companion/issues)

[Build from source](CONTRIBUTING.md) · [Suggest a feature](https://github.com/xBarbarionX/Refract-Companion/issues/new/choose) · [Changelog](CHANGELOG.md) · [MIT licence](LICENSE)

## Try a notification

1. Launch SteamVR and open a version of Refract with notification support. If your installed build lacks it, check **Properties → Betas** for Refract in your Steam Library and restart Refract after switching.
2. In Refract Companion, open **Notifications** and enter a **Title** and **Message**.
3. If the top-right indicator says **Local dashboard**, click it once. It should change to **VR sending on**. You can also enable **Live transport** in Notifications.
4. Select **Send**, then look for the notification in your headset. While the manual notification is still active, edit the message and select **Update last** to try updating it.

**Desktop Preview** (**Preview in VR scene**) and **Simulate** are local only. **Simulate** is the action shown when Live transport is off. **Acknowledged** means Refract returned a notification ID. Check the headset to confirm that the overlay actually appeared.

![History with three labelled, local sample messages in the v2.1.36 Windows interface](docs/gallery/notifications.png)

*Refract Companion v2.1.36 on Windows. Captured from the notification history view using a test profile with local sample messages.*

## Built for Marco’s Refract

[**Refract on Steam**](https://store.steampowered.com/app/4188380/) is Marco’s SteamVR overlay for interacting with the Windows desktop and applications in VR. Companion runs alongside it, monitors hardware and VR batteries, and can submit notifications to Refract. Refract handles the in-headset overlay. See the [official Refract website](https://refract.bun.uy/) and [documentation](https://refract.bun.uy/docs/).

Refract Companion is an independent community project by xBarbarionX. It is not an official Refract product and is not affiliated with, endorsed by or maintained by Marco or the Refract team.

**[Quick look · v2.1.35 · 22 seconds](https://github.com/xBarbarionX/Refract-Companion/raw/refs/heads/main/docs/gallery/preview.mp4)** · [Full walkthrough · v2.1.35 · 88 seconds](https://github.com/xBarbarionX/Refract-Companion/raw/refs/heads/main/docs/gallery/walkthrough.mp4) · [Setup](#get-started) · [Notification history](#notification-history) · [Credits](#credits)

[![Play or download the quick look featuring a simulated notification](docs/preview.png)](https://github.com/xBarbarionX/Refract-Companion/raw/refs/heads/main/docs/gallery/preview.mp4)

*Both silent MP4s show v2.1.35 on Windows. The landscape is a desktop simulation. The longer clip condenses a visible benchmark and shows tray and updater controls.*

[![Open the full walkthrough of the compact dashboard and four history graphs](docs/overview.png)](https://github.com/xBarbarionX/Refract-Companion/raw/refs/heads/main/docs/gallery/walkthrough.mp4)

*Live capture from v2.1.35 in compact mode. Select a graph for a closer look or export the sensor history as CSV. CPU temperature and package power were unavailable on this PC.*

## Get started

Use Windows 10 or 11 x64 with .NET Framework 4.8 and graphics support. Start as a standard user. Optional CPU support may request permission for the sensor helper. SteamVR and Refract are needed for their respective live features.

Download only from this repository. The in-app signature protects updates. The standalone file has no Windows publisher certificate and SmartScreen may warn. Keep Windows protections enabled. [Security and reporting](SECURITY.md).


1. Download **Refract-Companion.exe** above.
2. Save it in a folder you can write to. Keep it there if you enable Windows startup.
3. Double-click **Refract-Companion.exe** normally. No installer or Rust setup is needed.
4. Take the welcome tour or skip straight to Overview. Replay it anytime from **About**.

**Desktop only** — Explore the dashboard, history, simulations and visible benchmark straight away.

**In VR** — Open [Refract on Steam](https://store.steampowered.com/app/4188380/), follow the available installation or access options and launch Refract with SteamVR. For battery readings, connect supported devices in SteamVR and turn on **Monitor batteries** in Notifications. Refract is needed to display live alerts in VR. If your installed version lacks notification support, open Refract’s **Properties** in your Steam Library, check **Betas** for the build with notifications and restart Refract. Marco’s December beta also includes Refract’s own performance monitoring.

## Companion dashboard in SteamVR

1. Start SteamVR and Companion. In Companion, open **Desktop → SteamVR dashboard** and turn on **Companion tab**.
2. In the SteamVR dashboard, open **Refract Companion** to use the same settings and device information available on the desktop. Choose Compact, Comfortable or Large to size the VR panel independently. The tab stays available while the desktop app is minimized or hidden to tray.
3. To preview the floating welcome message, choose **Replay VR logo** and close the SteamVR dashboard.

Under **Desktop → Startup and shutdown**, **Start with SteamVR** registers Companion in SteamVR’s Startup Overlay Apps. This is separate from the original Refract app and from Windows Startup. **Start in system tray** keeps Companion’s window hidden at launch; double-click the tray icon to restore it. These options are off by default. If you move the portable EXE, disable the old SteamVR entry first and re-enable startup from the EXE in its new location.

The Companion tab works without the separate Refract overlay. Live Refract notifications still require Refract.

## Notification history

Open **Notifications → Notification history** to review missed Companion messages. Search titles and text, choose severity or source, or enter a local date such as `2026-12-14`. Sorting and date filtering use the latest change. Update Last keeps the original creation time, current text and edit count. Browsing never resends a message.

**Local** means no headset submission. **Submitted / unconfirmed** means an attempt started. **Acknowledged** means Refract returned an ID. **Failed** indicates a known connection failure. **Delivery unknown** means Companion could not confirm the result. None establishes that a user saw an overlay. Companion records its own manual messages, automatic temperature alerts and VR battery alerts. It cannot read other applications’ notifications.

### Privacy

Recording starts on. **Record locally** pauses future recording. **Delete** removes one message. **Clear all** asks for confirmation. The default is 100 entries, adjustable from 25 to 200 with a 5 MiB cap. Lowering the limit discards older messages.

History is plain text in `notifications.json` under **About → Local data**. Anyone with access to that folder can read it. Companion does not upload the history or add it to diagnostic reports. **Export matches** saves a separate JSON file after confirmation. Delete exported files separately and review them before sharing. **Copy** places text on the Windows clipboard.

## Gallery

<details>
<summary>Explore eight more screenshots from v2.1.35</summary>

| Notifications and monitoring | Personalisation and diagnostics |
| --- | --- |
| [![Composer and severity](docs/gallery/05-Composer.jpg)](docs/gallery/05-Composer.jpg) Compose and preview | [![Dark theme and accent choices](docs/gallery/12-Appearance.jpg)](docs/gallery/12-Appearance.jpg) Colours and cards |
| [![Temperature controls](docs/gallery/10-Alerts.jpg)](docs/gallery/10-Alerts.jpg) Temperature alerts | [![Light dashboard](docs/gallery/14-Compact-light.jpg)](docs/gallery/14-Compact-light.jpg) Compact light layout |
| [![Battery settings](docs/gallery/11-Battery-thresholds.jpg)](docs/gallery/11-Battery-thresholds.jpg) Device thresholds, not charge readings | [![Benchmark result](docs/gallery/18-History.jpg)](docs/gallery/18-History.jpg) One visible benchmark during recording |
| [![Tray options](docs/gallery/15-Desktop.jpg)](docs/gallery/15-Desktop.jpg) Tray unavailable in the capture session | [![About](docs/gallery/19-About-updates.jpg)](docs/gallery/19-About-updates.jpg) Signed update controls |

</details>

## Make it yours

| Goal | Where to go |
| --- | --- |
| Change colours, visible readings or memory units | **Appearance** · Choose percentages or GiB for RAM and VRAM |
| Set temperature warnings | **Notifications** · Choose separate CPU and GPU limits. Each sensor tracks its own cooldown |
| Monitor headset, controllers or trackers | **Notifications** · Start SteamVR, enable battery monitoring and choose low and critical thresholds separately for each group. Only supported devices report charge |
| Check background usage | **Diagnostics** · Run Full Benchmark measures the visible dashboard and tray mode, then restores the dashboard. Compare saved runs and copy a summary or export reports |
| Change startup or tray behaviour | **Desktop** · Double-click the tray icon to restore the window |

### Missing a CPU reading?

Open **Overview → CPU sensor setup**. The built-in LibreHardwareMonitor reader may need the standard PawnIO driver and permission for the sensor reader. The guide also covers HWiNFO64 shared memory as an alternative. CPU sensor setup is optional.

### Updates and local data

On v2.1.34 choose **About → Updates → Check for updates** while v2.1.35 or v2.1.36 is latest. The extra ZIP is for that updater. Earlier versions, or anyone who misses the transition, should exit from the tray and replace the old app with the EXE once. Keep the old filename if you have shortcuts. Your settings stay in place. New installations check GitHub Releases on launch and download signed updates. Choose **Update now** to restart or **Remind me later** to continue. Disable launch checks in **About → Updates**. Save pending edits before restarting. The updater removes its temporary backup once the new version confirms startup.

**About → Local data** opens your settings and benchmark folder. To report an issue, include the Companion version, steps to reproduce and what happened. Remove personal details before sharing screenshots or diagnostics.

## Contributing

Feedback and pull requests are welcome. [Start with the contributor guide](CONTRIBUTING.md) for Windows build instructions, tests and a map of the Rust and C# code. You can also [browse open issues](https://github.com/xBarbarionX/Refract-Companion/issues) or open a feature request without installing any development tools.

## Development and AI assistance

xBarbarionX created and maintains Refract Companion with assistance from ChatGPT by OpenAI for implementation, debugging, testing, design refinement and documentation. The maintainer is responsible for project decisions, testing, releases and ongoing support. OpenAI does not maintain, sponsor or endorse this project.

## Credits

Thanks to **Marco**, creator and developer of [Refract](https://store.steampowered.com/app/4188380/), and to the contributors behind egui, eframe, LibreHardwareMonitor and the other open-source components. Companion feedback belongs in this repository.

## Licence

The original Companion code is available under the [MIT licence](LICENSE). See [third-party notices](docs/THIRD-PARTY.md) for the bundled libraries, fonts and patched eframe.

