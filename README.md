# Refract Companion

A portable Windows dashboard for monitoring your PC and VR batteries while you play. Preview notifications on your desktop, then send them to your headset through Refract.

**[Download for Windows x64](https://github.com/xBarbarionX/Refract-Companion/releases/latest/download/Refract-Companion.exe)** · [Release notes](https://github.com/xBarbarionX/Refract-Companion/releases/latest) · [Report a problem](https://github.com/xBarbarionX/Refract-Companion/issues)

[Build from source](CONTRIBUTING.md) · [Suggest a feature](https://github.com/xBarbarionX/Refract-Companion/issues/new/choose) · [Changelog](CHANGELOG.md) · [MIT licence](LICENSE)

Independent community project. Refract Companion is not affiliated with the Refract team.

![Overview showing CPU, GPU, RAM and VRAM cards above four history graphs](docs/overview.png)

*Live capture from v2.1.35 in compact mode. Select a graph for a closer look or export the sensor history as CSV. CPU temperature and package power were unavailable on this PC.*

## Get started

Use Windows 10 or 11 x64 with .NET Framework 4.8 and graphics support. Start as a standard user. Optional CPU support may request permission for the sensor helper. SteamVR and Refract are needed for their respective live features.

Download only from this repository. The in-app signature protects updates. The standalone file has no Windows publisher certificate and SmartScreen may warn. Keep Windows protections enabled. [Security and reporting](SECURITY.md).


1. Download **Refract-Companion.exe** above.
2. Save it in a folder you can write to. Keep it there if you enable Windows startup.
3. Double-click **Refract-Companion.exe** normally. No installer or Rust setup is needed.
4. Take the welcome tour or skip straight to Overview. Replay it anytime from **About**.

## Try a notification

Open **Notifications**, type a message and select **Preview in VR scene**. Move the card, switch between day and night, or try a low battery warning. The preview stays on your desktop. Actual headset placement and styling may differ.

![Desktop simulation of a notification floating over a moonlit lake](docs/preview.png)

*The moonlit scene is a desktop simulation. You can try it without connecting a headset.*

For headset delivery, start Refract, click **Local dashboard** in the top-right corner to turn on VR sending, then choose **Send**. **Update last** edits the active message.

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

On v2.1.34 choose **About → Updates → Check for updates** while v2.1.35 is latest. Its extra ZIP is for that updater. Earlier versions, or anyone who misses the transition, should exit from the tray and replace the old app with the EXE once. Keep the old filename if you have shortcuts. Your settings stay in place. New installations check GitHub Releases on launch and download signed updates. Choose **Update now** to restart or **Remind me later** to continue. Disable launch checks in **About → Updates**. Save pending edits before restarting. The updater removes its temporary backup once the new version confirms startup.

**About → Local data** opens your settings and benchmark folder. To report an issue, include the Companion version, steps to reproduce and what happened. Remove personal details before sharing screenshots or diagnostics.

## Contributing

Feedback and pull requests are welcome. [Start with the contributor guide](CONTRIBUTING.md) for Windows build instructions, tests and a map of the Rust and C# code. You can also [browse open issues](https://github.com/xBarbarionX/Refract-Companion/issues) or open a feature request without installing any development tools.

The original Companion code is available under the [MIT licence](LICENSE). See [third-party notices](docs/THIRD-PARTY.md) for the bundled libraries, fonts and patched eframe.
