<p align="center">
  <img src="assets/adolfcleanner.svg" width="96" height="96" alt="AdolfCleanner logo">
</p>

<h1 align="center">AdolfCleanner</h1>

<p align="center">
  More FPS, less input lag and more free space on your Windows PC.<br>
  Free, with no account and no ads.
</p>

<p align="center">
  <a href="../../releases/latest/download/AdolfCleanner.exe"><strong>Download for Windows</strong></a>
  ·
  <a href="https://adolfius77.github.io/AdolfCleanner/en/">Website</a>
  ·
  <a href="README.md">Español</a>
</p>

<p align="center">
  <img src="docs/img/en/overview.webp" width="830" alt="Overview page, with the PC health score, the Boost FPS button and the usage of the processor, memory, graphics card and drive">
</p>

## What it does

- **Raises your FPS.** It checks your PC and lists what is left to do, from most to least gain. **Optimize all** applies it after a single review.
- **Lowers input lag.** Up to 13 settings that make Windows, the graphics card, the mouse and the keyboard respond sooner. It never turns V-Sync on.
- **Tunes your games.** It has graphics profiles for Fortnite, GTA V, FiveM, Counter-Strike 2, League of Legends, Minecraft, Roblox, Rocket League, Apex Legends, Deadlock, Dota 2 and other Unreal Engine games.
- **Measures the result.** The FPS meter counts your game's real FPS for 30 seconds, says what is holding it back and compares before and after.
- **Frees up space.** It scans each drive and separates what is safe to delete, what you should check first and what to leave alone.
- **Uninstalls.** It removes programs, Microsoft Store apps and several built-in Windows apps at once.

It comes in 14 languages, and you can add your own.

<p align="center">
  <img src="docs/img/en/turbo.webp" width="400" alt="Turbo page, with the steps that give the most FPS first">
  <img src="docs/img/en/fps-meter.webp" width="400" alt="FPS meter, with a game's FPS before and after a change">
</p>
<p align="center">
  <img src="docs/img/en/input-lag.webp" width="400" alt="Input lag page, with the settings that make the PC respond sooner">
  <img src="docs/img/en/cleanup.webp" width="400" alt="Cleanup page, with what takes up space on a drive and what can be deleted">
</p>
<p align="center"><sub>The images use sample data. They are not measured results.</sub></p>

## Download

1. Get [AdolfCleanner.exe](../../releases/latest/download/AdolfCleanner.exe). It is 3 MB.
2. Open it. There is nothing to install.

You need 64-bit Windows 10 or 11. The graphics card settings are for NVIDIA; everything else works on any PC.

Already using it? Get the new file, close the app and replace the old one. Your settings are kept. Since 0.9.4, the app tells you when there is a new version.

> [!NOTE]
> **Do you see "Windows protected your PC"?** Windows warns you when an app is new and unsigned, like this one. Check that you downloaded it from this page and choose **More info → Run anyway**.

GitHub builds each version from this code, Microsoft's antivirus scans it and it is published with its SHA-256 hash. To compare it with your file, use this command in PowerShell:

```powershell
Get-FileHash .\AdolfCleanner.exe
```

## What it changes on your PC

- You see the list of changes before applying them. Nothing is touched until you confirm.
- The app saves the previous value of every setting. You can bring them back one by one or all together in **Settings → Restore all**.
- It opens without administrator permission. It asks for it only to change the **Turbo** and graphics card settings, and to use the **FPS meter**.
- It does not turn off Defender, User Account Control or Windows Update.

> [!WARNING]
> **Turbo → Unsafe** has two settings that turn off Windows protections: memory integrity and virtualization isolation. They explain what is left exposed and ask for a separate confirmation. **Optimize all** never includes them.
>
> **Restore** brings back settings, not files. Whatever you delete permanently or uninstall cannot be recovered from the app.

The FPS you gain depend on your PC and on each game. Measure before and after with the **FPS meter**.

## Privacy

There is no account, no ads and no telemetry. The app connects to the Internet for two things only:

- **Telling you about new versions.** Once a day it checks GitHub for the latest one. It sends nothing from your PC and downloads nothing; GitHub sees your IP address, like any page you visit. You can turn it off in **Settings → Tell me about new versions**.
- **The connection test**, only when you start it. It asks your router and a public Cloudflare server (`1.1.1.1`).

## More information

These documents are in Spanish:

- [User guide](docs/GUIA.md): every page of the app, step by step.
- [Turbo and FPS meter](docs/TURBO.md): what each setting writes, how much it was measured to help, the sources and the tricks that were ruled out.
- [Input lag](docs/LATENCIA.md) and [graphics per game](docs/GRAFICOS.md).
- [What's new](CHANGELOG.md) in each version.

## Something wrong?

Choose **Activity → Copy diagnostics** and paste it in a [new issue](../../issues/new). It does not include your user name or the paths of your folders, but issues are public: take a look at it before sending.

## Build

With the GNU toolchain of Rust 1.88 or later and MinGW-w64 in your PATH:

```powershell
cargo build --release --locked
```

[Development](docs/DESARROLLO.md) (in Spanish) covers the requirements, the tests, how the code is organized and how a version is published.

[![Tests and publishing](https://github.com/Adolfius77/AdolfCleanner/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Adolfius77/AdolfCleanner/actions/workflows/ci.yml)

## License

© 2026 The AdolfCleanner authors, under the [GPL-3.0 or later](LICENSE). You can use, study, modify and share AdolfCleanner. If you publish a modified version, its code has to be free too. The licenses of third-party pieces are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

Windows, NVIDIA, Fortnite and the other names are trademarks of their owners. This project is not affiliated with them.
