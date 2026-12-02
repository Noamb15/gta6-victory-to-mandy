![Victory to Mandy: GTA VI saves between Victory and Mandy, works both ways](docs/images/banner.png)

# Victory to Mandy: move GTA 6 saves between Victory and Mandy (works both ways)

Move your **GTA VI story saves** between the two PC emulators **Victory** and **Mandy** (the Leonida launcher).
**It works both ways:** **Victory ➜ Mandy** and **Mandy ➜ Victory**, in one small app.

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/L4L01R5S8A)

**[⬇ Download Victory-to-Mandy.exe](https://github.com/Noamb15/gta6-victory-to-mandy/releases/latest/download/Victory-to-Mandy.exe)** (Windows, nothing to install)

- **No keys, no decryption.** Victory and Mandy keep GTA VI saves in the same format, so your saves are copied **byte for byte**.
  Only the zip around them is different.
- **Your profile stays.** The emulator you move to keeps its own profile and game settings.
- **Nothing is changed in your save folders.** The app only reads them and writes one zip. You load that zip with the emulator's own
  import (Victory: **F1 › IMPORT SAVE**; Mandy: **Saves › Restore …**), and both make a backup of your old saves first.

Coming from a **PS5**? Use [gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory) (PS5 ⇄ Victory and Mandy).

![The app](docs/images/1-app-opened.png)

---

## What you need

- **Victory** ([VIctory](https://github.com/Marvisak/VIctory) / [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA))
  with the in-game **F1** menu (**EXPORT SAVE / IMPORT SAVE**), and/or
- **Mandy** ([ProjectLeonida/mandy](https://github.com/ProjectLeonida/mandy)) with the **Leonida launcher** (its **Saves** page has **Back up** and **Restore …**).
- Windows 10 or 11.

## How to use it

1. Open **Victory-to-Mandy.exe**.
2. Under **Which way?**, pick **Victory ➜ Mandy** or **Mandy ➜ Victory**.
3. **Your saves** are found on this PC by themselves. To use a zip instead, press **Choose...**
   (a Victory zip from **F1 › EXPORT SAVE**, or a Mandy zip from the launcher's **Saves › Back up**). You can also drop a zip on the window:
   the app picks the right direction by itself.
4. **Save it in** is filled in for you (see below). Change it with **Choose...** if you want.
5. Press **Move saves**, then do the **Next** steps shown in the green box.

### Victory ➜ Mandy

The zip goes to Mandy's **save-backups** folder by default (`%LOCALAPPDATA%\Leonida\d3d12\save-backups`), because that is where the
launcher's **Restore …** window opens.

1. Close the game.
2. In the **Leonida launcher**, open **Saves**, press **Restore …**, pick **Victory saves for Mandy restore.zip** and press **Yes**.
3. Start the game and load your save.

Mandy backs up your current saves first, and **only replaces the save slots that are in the zip**. Your Mandy profile, game settings and
other save slots stay.

![Victory ➜ Mandy done](docs/images/victory-to-mandy-done.png)

### Mandy ➜ Victory

The zip goes to your game's **Saves** folder by default (next to `game_scarlett_master.exe`; the app finds it through the Leonida
launcher's game folder setting). Victory's **IMPORT SAVE** lists the zips in that folder.

1. Start the game in Victory and press **F1 › IMPORT SAVE**.
2. Pick **Mandy saves for Victory import.zip** and restart the game.

Victory saves your old saves as **"backup before import"** first. The zip also carries your **Victory profile** and any **Victory save
slots that Mandy doesn't have**, so those stay too. Victory keeps its own game settings.

![Mandy ➜ Victory done](docs/images/mandy-to-victory-done.png)

## Command line

The same exe works without a window:

```
Victory-to-Mandy.exe victory-to-mandy [Victory export zip / folder, or - for this PC] [where to save: folder or .zip]
Victory-to-Mandy.exe mandy-to-victory [Mandy backup zip / folder, or - for this PC] [where to save: folder or .zip]
```

With nothing after the direction, it uses this PC's saves and the usual folder. The messages are shown in the terminal and saved as
`victory-to-mandy.log` next to the zip. Exit code: `0` done, `1` a problem you can fix (the message says what), `2` something else.

## Troubleshooting

| Message | What to do |
|---|---|
| **No Victory / Mandy saves were found on this PC** | Play and save once in that emulator, or press **Choose...** and pick a zip (Victory: F1 › EXPORT SAVE; Mandy: Saves › Back up). |
| **That zip is a Victory save, not a Mandy save** (or the other way round) | Pick the other direction at the top, or choose the right zip. Dropping the zip on the window picks the direction for you. |
| **That zip is a PS5 save** | Use [gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory) for PS5 saves. |
| **Could not read your Victory profile cleanly** | The game was probably saving. Wait a few seconds and try again. |
| A save is **left out** | No complete copy of it was found (the game was saving right then). Save again in the game and try again. |

If something else goes wrong, open an [issue](https://github.com/Noamb15/gta6-victory-to-mandy/issues) and paste the text from **Show details**.

## How it works

Both emulators keep GTA VI's saves in the same Xbox layout:

```
<data>\7952987A\saves\0009000000000001\00000000-0000-0000-0000-00007952987a\
    SARC0000~f3a9b4e1a0576c96\v1\0          the save (ASAV file)
                                \1          the 296-byte save header
                                \manifest   the container's name and its file names
    Player~333dc56ddffd8ea0\v48\...         the profile
    SettingsProfileSettings~...\v3\...      the game settings
```

- Victory: `%LOCALAPPDATA%\victory\data`. Mandy: `%LOCALAPPDATA%\Leonida\d3d12\data` (or the launcher's **Data folder** setting).
- For each story save (`SARC…`) the app takes the **newest complete version** (`0`, `1` and `manifest` must be there and belong together;
  if the game is writing a save right now, the version before it is used).
- **Victory ➜ Mandy:** the zip has paths that start at the user folder (`0009000000000001/…/SARC0000~…/v1/0`) and no folder entries,
  which is what Mandy's restore (`tools/leonida_saves.py`) checks. Only story saves go in, so Mandy keeps everything else.
- **Mandy ➜ Victory:** the zip has paths that start with `saves/` and folder entries, like Victory's own **EXPORT SAVE** zip, without the
  `storage/` folder (so Victory keeps its own settings). Victory replaces its whole saves folder on import, so the zip also holds Victory's
  profile and its other save slots.
- The written zip is read back and every file is compared with the original before the app says it's done.

Tested on copies of real saves: Mandy's own `zip_containers`, `restore` and `scan` accept the Victory ➜ Mandy zip (profile, settings and
other slots stay), the Mandy ➜ Victory zip has the same layout as a real Victory export, and every story save comes through byte for byte.

| File | What it does |
|---|---|
| [`src/layout.rs`](src/layout.rs) | the save layout, where each emulator keeps its saves, reading saves from a folder or a zip |
| [`src/transfer.rs`](src/transfer.rs) | moving the saves: which ones go, which stay, writing and checking the zip |
| [`src/files.rs`](src/files.rs) | reading and writing zip files |
| [`src/gui/ui.rs`](src/gui/ui.rs) | the window ([egui](https://github.com/emilk/egui)), the same look as gta6-ps5-to-victory |
| [`src/bin/app.rs`](src/bin/app.rs) | the app: the window and the command line |

## Build it yourself

You need [Rust](https://rustup.rs/) on Windows.

```
cargo build --release
```

The app is `target\release\Victory-to-Mandy.exe`.

## Credits

- **[Marvisak](https://github.com/Marvisak)**: [VIctory](https://github.com/Marvisak/VIctory), the Xbox Series compatibility layer, with its save export and import.
- **[trustno1-coder](https://github.com/trustno1-coder)**: [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA), with the **F1 › EXPORT SAVE / IMPORT SAVE** menu this tool's zips are made for.
- **[ProjectLeonida](https://github.com/ProjectLeonida)**: [Mandy](https://github.com/ProjectLeonida/mandy) and the Leonida launcher, whose save layout and **Saves › Back up / Restore** this tool follows.
- **[egui / eframe](https://github.com/emilk/egui)** (the window), **[rfd](https://github.com/PolyMeilex/rfd)** (file dialogs) and the Rust crates `zip`, `flate2`, `serde_json`, `png` and `chrono`, all MIT / Apache-2.0.
- Made by [Noamb15](https://github.com/Noamb15) with help from Claude (Anthropic). Also by Noamb15: [gta6-ps5-to-victory](https://github.com/Noamb15/gta6-ps5-to-victory).

## Disclaimer

Unofficial fan tool. Not affiliated with or endorsed by Rockstar Games, Take-Two, Microsoft, or the VIctory or Mandy developers.
This repo contains **no game files, no saves and no keys**. Only use it with your own saves. Keep backups.

## License

[MIT](LICENSE). The app shows **"Made by Noamb15"** at the bottom; clicking it opens [@BusiNoam on X](https://x.com/BusiNoam).
Next to it are links to this repo and to Ko-fi. If this tool helped you, you can support it there:

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/L4L01R5S8A)
