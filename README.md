<p align="center">
  <img src="docs/tube/logo.png" width="128" alt="Tube Launcher logo">
</p>

<h1 align="center">Tube Launcher</h1>

<p align="center"><b>A Minecraft: Java Edition launcher for Android.</b><br>Native, no Java virtual machine and no OpenGL translation layer.</p>

<p align="center">
  <a href="https://github.com/skymc11mk/Tube-launcher/releases"><b>Download</b></a> ·
  <a href="https://discord.gg/azyT6dNJb"><b>Discord</b></a> ·
  <a href="https://www.youtube.com/@sky_55m"><b>YouTube</b></a>
</p>

![Tube Launcher](docs/tube/banner.png)

> Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft. Tube Launcher contains no Minecraft code, assets or data: you need your own legally obtained copy of Minecraft: Java Edition.

## What it is

Tube Launcher is a first release (version 1) of a launcher and game client for Android phones. It is built on the open source [Starling](https://github.com/starling-client/starling) and [Horizon](https://github.com/ludovic111/horizon) projects (MIT license), with its own look and additions.

## What you get

- **A launcher before the game:** profiles, installed content you can turn on and off, and a catalog of mods, resource packs and shader packs.
- **Library:** manage your worlds, data packs and modpacks in one place, import a `.hpack`, and download data packs.
- **Studio:** see every installed `.hmod` with its version, size, dependencies and pictures; save and apply mod sets (Loadouts); check problems (Radar); make and restore world copies (Restore).
- **Touch controls:** an editable layout, and you can import a control preset (`.json`) made by someone else.
- **Your own background:** pick a picture for the launcher.
- **Mods, resource packs, shader packs and servers** through the engine underneath.

## Install

1. Open the [Releases](https://github.com/skymc11mk/Tube-launcher/releases) page and download the APK for your phone. Most modern phones need the `arm64-v8a` file.
2. Open it and allow installing from your browser or file manager.
3. Sign in with a Microsoft account that owns Minecraft: Java Edition, or play offline.

You need Android 8 or newer, a compatible graphics driver and about 2 GB of free space. On the first start the app prepares the game's files on the phone, once.

## Known limits

- The launcher text is in English only (the fonts have no Arabic or Chinese).
- Some features are not made yet: automatic restore points before mod changes, mod update comparison, share codes.
- This is an early release: please report problems on Discord.

## Credits and license

Built on [Starling](https://github.com/starling-client/starling) and [Horizon](https://github.com/ludovic111/horizon). Released under the [MIT license](LICENSE); the original authors' notices stay in the license file.

## Build from source

See the original project's instructions in `docs/` and `.github/workflows/android.yml`.
