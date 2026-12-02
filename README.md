<div align="center">

# GTA Studio

**An all-in-one modding studio for GTA San Andreas (PC).**
IMG, TXD, DFF, COL, IFP, IPL/IDE, GXT, audio, `data/` files, ModLoader and AI agents — in one desktop app.

**English** · [Português](README.pt-BR.md) · [Español](README.es.md) · [Русский](README.ru.md)

![GTA Studio home screen](docs/screenshots/home.jpg)

</div>

---

## Why GTA Studio?

San Andreas modding still runs on a toolbox of 15–20 year-old programs: one for IMG archives, another for textures, another for the map, another for animations, another for subtitles… GTA Studio puts that whole workflow in a single modern app, built around how the community actually mods today:

- **ModLoader first.** Every editor can save into `modloader/` so your game folder stays untouched — or save straight into the game when you want to.
- **Never lose an original.** Saving directly into the game always keeps a `.bak` copy of the file it replaced.
- **See it before you ship it.** Textures, models, collisions, animations, effects, vehicles and the map are all shown in 3D, using the game's own files.
- **Knows what is vanilla.** A built-in manifest of the original PC files tells you what is intact, modified, missing or overridden by ModLoader.

> Built and tested for **GTA San Andreas PC**. Some format readers also understand GTA III / Vice City files, but those games are not tested or supported.

---

## Features

### Game files

| | |
| :--- | :--- |
| **IMG Explorer** — open, extract, add, replace, rename and remove entries in `.img` archives (v1 `.dir`+`.img` and v2). Rebuild/defragment to drop wasted space, integrity check, and inspect TXDs inside the archive without extracting. | ![IMG Explorer](docs/screenshots/img.jpg) |
| **TXD Editor** — DXT1/3/5, paletted (PAL4/PAL8) and raw RGBA formats, mipmap generation, RGB / alpha / mixed views, ZModeler-style `_a` alpha naming, undo/redo, save straight back into an `.img`. Tolerant mode opens TXDs other tools broke. Edit textures in an external editor (ArtCraft, Photoshop, GIMP…) with live reload. | ![TXD Editor](docs/screenshots/txd.jpg) |
| **ID Catalog** — every model in your install by ID, DFF and TXD, with a 3D preview, built from `gta.dat`, the IDE sections and the game's names. DFF checker, UV flip and binary IPL decompiler included. | ![ID Catalog](docs/screenshots/catalog.jpg) |
| **Data Folder** — visual editors for `handling.cfg`, `carcols.dat`, `vehicles.ide`, `peds.ide`, `pedstats.dat`, `ped.dat`, `popcycle.dat`, `cargrp.dat`/`pedgrp.dat`, `shopping.dat`/`carmods.dat`, `weapon.dat`/`melee.dat` and more, with an explanation for each field and 3D previews (car paint, weapons). | ![Data Folder](docs/screenshots/data.jpg) |

### World

| | |
| :--- | :--- |
| **Map Editor** — load IPL regions in 3D, move/rotate/add objects with a gizmo and angle snap, preview the 23 weathers and the 24-hour `timecyc.dat` lighting, undo/redo, and save to the IPL or to ModLoader. | ![Map Editor](docs/screenshots/map.jpg) |
| **3D Regions** — browse the state of San Andreas by region (Los Santos, San Fierro, Las Venturas, countryside, desert, interiors) and open any object in the viewer or the map editor. | ![3D Regions](docs/screenshots/regions.jpg) |
| **Paths Editor** — see and edit the car and pedestrian path nodes in 3D, then test a route by driving a car or walking an NPC along it. | ![Paths Editor](docs/screenshots/paths.jpg) |
| **Director Mode** — build scenes with actors, vehicles and cameras on the real map, animate them on a timeline and record takes to video. | ![Director Mode](docs/screenshots/director.jpg) |

### Models & animation

| | |
| :--- | :--- |
| **3D Garage** — vehicles in 3D with their paint jobs, tuning parts and a real-time physics preview driven by `handling.cfg`. | ![3D Garage](docs/screenshots/garage.jpg) |
| **Effects Manager** — view, play and edit explosions, fire, smoke and the game's other particle systems from `effects.fxp`. | ![Effects Manager](docs/screenshots/effects.jpg) |

Also included:

- **Viewport 3D** — DFF models with textures, materials, damage parts, LODs, day/night prelight and collision (`COLL`, `COL2`, `COL3`, `COL4`, standalone `.col` or embedded).
- **IFP Animations** — `ANP3` and `ANPK` packs played on skinned peds at 60 FPS: rename, duplicate, delete, merge, remove translation keys, convert between versions and give the ped a weapon while it plays.
- **Rigging & 3D** — skeletons, skin weights and character conversion.

### Media & texts

| | |
| :--- | :--- |
| **Audio** — browse and play every SFX bank and stream (radio, cutscenes) with community names for the sounds. Replace a sound with MP3, WAV, FLAC, OGG, M4A or AAC: it is converted to the format the game expects. | ![Audio](docs/screenshots/audio.jpg) |
| **Subtitles & Texts** — edit `.gxt` files with readable key names, an in-game subtitle preview, one-click colour and button tags (`~r~`, `~n~`, `~k~~PED_FIREWEAPON~`…) and JSON export/import for translators. | ![Subtitles & Texts](docs/screenshots/gxt.jpg) |

- **Savegames** — edit savegames and manage backups.

### Mods & automation

| | |
| :--- | :--- |
| **ModLoader** — install ModLoader from its official GitHub release, enable/disable mods, set priorities, manage profiles and `IgnoreMods`, and see which mods overwrite the same file. | ![ModLoader](docs/screenshots/modloader.jpg) |

- **Integrity** — compares your install with a manifest of the original PC files (CRC-32 and size) and restores modified or missing files from a clean copy or a `.bak`.
- **History** — a log of every file the studio wrote, where, and whether it went through ModLoader.
- **Batch** — mass export, convert and build TXDs.
- **MCP (AI)** — `gta-studio-mcp.exe` exposes about 140 studio tools to AI agents (Claude, VS Code and other MCP clients). A safety profile limits it to read-only or ModLoader-only writes. The app generates the client config for you.

### Interface languages

English, Português, Español and Русский. The app opens in English the first time and remembers the language you pick.

---

## Getting started

1. Download the installer from the [Releases](../../releases) page (`GTA Studio_x.y.z_x64-setup.exe` or the `.msi`).
2. Install and open GTA Studio.
3. Click **Change GTA folder** and pick your GTA San Andreas folder. The studio remembers it.
4. Pick a tool on the home screen. Click the logo in the top-left corner to come back.

To use the AI tools, put `gta-studio-mcp.exe` in the app's folder and open **MCP (AI)** to copy the config for your client.

**Requirements:** Windows 10/11 x64 and a GTA San Andreas PC install. ModLoader is optional but recommended.

---

## Safe modding

- **ModLoader by default** — choose *Save to ModLoader* and your changes go to `modloader/` instead of the original file.
- **`.bak` on direct saves** — writing into the game folder first keeps a backup of the original.
- **Everything is logged** — the History screen shows what was written and where.
- **Shared reads** — IMG and audio files are read in streaming mode, so the studio does not lock them.

Still, back up your game folder before big changes.

---

## Building from source

Requirements: Node.js 18+, Rust (via `rustup`) and the Visual Studio C++ Build Tools.

```bash
npm install
npm run tauri dev                   # run in development
npm run tauri build                 # build the app and installers
cargo build --release -p gta-mcp    # build gta-studio-mcp.exe
cargo test --workspace              # run the Rust tests
```

The installers end up in `target/release/bundle/` and the executables in `target/release/`.

Some tests read a real game install when one is present: set `GTA_SA_DIR` to a clean copy of the game (default: `Documents\Grand Theft Auto San Andreas`).

**Stack:** Tauri 2, Rust, React 19, TypeScript, Three.js (WebGL2) and Tailwind CSS.

---

## Contributing

Bug reports, format samples that fail to open, translations and pull requests are welcome. When reporting a problem, say which file and which screen you used, and whether the file came from the original game or a mod.

---

## License

GTA Studio is free for personal, hobby, educational and other noncommercial use. You may share it and modify it, but **you may not sell the software or use it commercially**. **What you create with it is yours**: videos, films, streams and mods (textures, maps, vehicles, etc.) may be monetized or sold freely. Mod sites may host the free download using the unmodified files from [Releases](https://github.com/CleanMent1/gta-studio/releases). Publishing versions with malware or any malicious code is prohibited. See [LICENSE](LICENSE) ([PolyForm Noncommercial 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0)).

---

## Disclaimer

GTA Studio is a fan-made tool for modding and research. It is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive. Grand Theft Auto and GTA San Andreas are trademarks of Take-Two Interactive. The studio ships no game files — you need your own copy of the game.
