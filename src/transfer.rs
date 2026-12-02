//! Moving the saves: read the story saves of one emulator, and write the zip the other one takes in.
//!
//!   Mandy -> Victory: a zip for Victory's F1 > IMPORT SAVE. Victory replaces its whole saves folder on import
//!     (it keeps its game settings), so the zip also carries everything of Victory's own that should stay:
//!     its profile ("Player") and its story saves in slots Mandy doesn't have.
//!   Victory -> Mandy: a zip for the Leonida launcher's Saves > Restore. Mandy only replaces the containers that
//!     are in the zip, so the zip holds just the story saves; Mandy keeps its own profile and other slots.
//! The save files are copied byte for byte. The written zip is read back and checked before it is reported.

use crate::files::{self, free_name};
use crate::layout::{self, Container, Emu, Found, ZipKind};
use crate::{show_path, Error, Log, Result};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Which way the saves go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    MandyToVictory,
    VictoryToMandy,
}

impl Direction {
    pub fn from(self) -> Emu {
        match self {
            Direction::MandyToVictory => Emu::Mandy,
            Direction::VictoryToMandy => Emu::Victory,
        }
    }
    pub fn to(self) -> Emu {
        self.from().other()
    }
    pub fn label(self) -> &'static str {
        match self {
            Direction::MandyToVictory => "Mandy -> Victory",
            Direction::VictoryToMandy => "Victory -> Mandy",
        }
    }
    /// The file name of the zip this direction makes.
    pub fn out_name(self) -> &'static str {
        match self {
            Direction::MandyToVictory => "Mandy saves for Victory import.zip",
            Direction::VictoryToMandy => "Victory saves for Mandy restore.zip",
        }
    }
    /// What to do with the zip: (the main step, more).
    pub fn next_steps(self) -> (&'static str, &'static str) {
        match self {
            Direction::MandyToVictory => (
                "Next: make sure this zip is in the Saves folder next to your game (game_scarlett_master.exe). Start the game in Victory, press F1 > IMPORT SAVE, pick this zip, and restart the game.",
                "Victory puts the import in place at the next start, after saving your old saves as \"backup before import\".",
            ),
            Direction::VictoryToMandy => (
                "Next: close the game. In the Leonida launcher open Saves, press Restore ..., pick this zip and press Yes. Then start the game and load your save.",
                "Mandy backs up your current saves first, and only replaces the save slots that are in this zip.",
            ),
        }
    }
}

/// The default folder for the zip: Victory's import zips go in the game's Saves folder (found through the
/// Leonida launcher's game folder setting); Mandy's in its save backups folder, where Restore ... opens.
pub fn default_folder(dir: Direction) -> Option<PathBuf> {
    match dir {
        Direction::MandyToVictory => layout::launcher_game_folder().map(|g| g.join("Saves")).filter(|s| s.is_dir()),
        Direction::VictoryToMandy => layout::mandy_backups_folder(),
    }
}

/// target: a folder (for Victory the game folder works too: its Saves folder is used) or a .zip file name.
pub fn output_path(target: &Path, dir: Direction) -> Result<PathBuf> {
    if target.to_string_lossy().to_lowercase().ends_with(".zip") {
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        return Ok(target.to_path_buf());
    }
    let mut t = target.to_path_buf();
    if t.join("game_scarlett_master.exe").is_file() {
        t = t.join("Saves"); // the game folder was chosen: use its Saves folder
    }
    std::fs::create_dir_all(&t)?;
    Ok(free_name(&t.join(dir.out_name())))
}

pub struct Outcome {
    pub zip: PathBuf,
    /// the story saves moved
    pub moved: Vec<String>,
    /// story saves that were damaged and left out
    pub skipped: Vec<String>,
}

/// The story saves of the source: `source` (a zip or folder), or None for this PC's saves of `dir.from()`.
fn read_stories(dir: Direction, source: Option<&Path>, log: Log) -> Result<Found> {
    let from = dir.from();
    let (found, kind, place) = match source {
        Some(p) => layout::read_source(p)?,
        None => {
            let folder = from.save_folder().ok_or_else(|| {
                Error::user(match from {
                    Emu::Mandy => "No Mandy saves were found on this PC.\nPlay and save in Mandy first, or choose a backup zip from the Leonida launcher (Saves > Back up).",
                    Emu::Victory => "No Victory saves were found on this PC.\nPlay and save in Victory first, or choose a zip made by F1 > EXPORT SAVE.",
                })
            })?;
            (layout::read_folder(&folder)?, None, folder)
        }
    };
    log(&format!("Reading {} saves: {}", from.name(), show_path(&place)));
    if kind == Some(ZipKind::Ps5) {
        return Err(Error::user(
            "That zip is a PS5 save. This tool moves saves between Victory and Mandy.\nFor PS5 saves use gta6-ps5-to-victory: https://github.com/Noamb15/gta6-ps5-to-victory",
        ));
    }
    let wrong = match (kind, from) {
        (Some(ZipKind::Victory), Emu::Mandy) => Some("a Victory save (F1 > EXPORT SAVE)"),
        (Some(ZipKind::Mandy), Emu::Victory) => Some("a Mandy save backup"),
        _ => None,
    };
    if let Some(w) = wrong {
        log(&format!("  note: this zip looks like {}; its saves are used anyway (both keep the same files).", w));
    }
    let stories: Vec<Container> = found.containers.into_iter().filter(|c| c.is_story()).collect();
    let damaged: Vec<String> = found.damaged.into_iter().filter(|n| layout::is_story(n)).collect();
    Ok(Found { containers: stories, damaged })
}

/// Everything in this PC's Victory saves that stays after the import: the profile and the story saves in
/// slots the Mandy saves don't have. Never the game settings (Victory keeps those itself).
fn victory_keep(moving: &BTreeSet<String>, log: Log) -> Result<Vec<Container>> {
    let Some(folder) = Emu::Victory.save_folder() else {
        log("No Victory saves on this PC yet: the game makes a new profile after the import.");
        return Ok(Vec::new());
    };
    let found = layout::read_folder(&folder)?;
    let profile_damaged: Vec<&String> = found.damaged.iter().filter(|n| !layout::is_story(n) && !layout::is_settings(n)).collect();
    if !profile_damaged.is_empty() {
        let list: Vec<String> = profile_damaged.iter().map(|s| s.to_string()).collect();
        return Err(Error::user(format!(
            "Could not read your Victory profile ({}) cleanly.\nIf the game is saving right now, wait a few seconds and try again.\nStopping so your profile isn't lost. If it keeps happening, please open an issue on GitHub.",
            list.join(", ")
        )));
    }
    for d in found.damaged.iter().filter(|n| layout::is_story(n) && !moving.contains(*n)) {
        log(&format!("  note: your Victory save {} looks damaged and is not carried over (Victory's own backup before import keeps it).", d));
    }
    let keep: Vec<Container> = found.containers.into_iter().filter(|c| !layout::is_settings(&c.name) && !moving.contains(&c.name)).collect();
    let profile: Vec<String> = keep.iter().filter(|c| !c.is_story()).map(|c| format!("{} ({})", c.name, c.version)).collect();
    let stories: Vec<&Container> = keep.iter().filter(|c| c.is_story()).collect();
    if profile.is_empty() {
        log("No Victory profile found on this PC: the game makes a new one after the import.");
    } else {
        log(&format!("Keeping your Victory profile: {}", profile.join(", ")));
    }
    if !stories.is_empty() {
        log("Keeping your other Victory saves (slots Mandy doesn't have):");
        for c in stories {
            log(&format!("  {}", c.describe()));
        }
    }
    Ok(keep)
}

/// The zip entries: (path, is a folder, data).
pub fn zip_entries(to: Emu, containers: &[Container]) -> Vec<(String, bool, Vec<u8>)> {
    let root = match to {
        Emu::Victory => format!("saves/{}/{}/", layout::USER, layout::SCID),
        Emu::Mandy => format!("{}/{}/", layout::USER, layout::SCID),
    };
    let mut sorted: Vec<&Container> = containers.iter().collect();
    sorted.sort_by(|a, b| a.folder().cmp(&b.folder()));
    let mut out = Vec::new();
    if to == Emu::Victory {
        // Victory's own export zips list every folder, from "saves/" down
        let mut acc = String::new();
        for part in root.trim_end_matches('/').split('/') {
            acc.push_str(part);
            acc.push('/');
            out.push((acc.clone(), true, Vec::new()));
        }
    }
    for c in sorted {
        let base = format!("{}{}/{}/", root, c.folder(), c.version);
        if to == Emu::Victory {
            out.push((format!("{}{}/", root, c.folder()), true, Vec::new()));
            out.push((base.clone(), true, Vec::new()));
        }
        // "0", "1", "manifest" first, like the emulators write them
        for (name, data) in &c.files {
            out.push((format!("{}{}", base, name), false, data.clone()));
        }
    }
    out
}

/// Writes the zip and reads it back: every file must be there with the same bytes, in the layout the
/// emulator takes in (Mandy's restore: at least 5 path parts, no folder entries, no "storage").
fn write_and_check(out: &Path, to: Emu, containers: &[Container]) -> Result<()> {
    let entries = zip_entries(to, containers);
    let when = files::zip_now();
    let list: Vec<(String, bool, zip::CompressionMethod, zip::DateTime, &[u8])> = entries
        .iter()
        .map(|(p, is_dir, d)| (p.clone(), *is_dir, if *is_dir { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }, when, d.as_slice()))
        .collect();
    files::write_zip(out, &list)?;
    let back = files::read_zip(&std::fs::read(out)?)?;
    let bad = |m: String| Error::other(format!("The new zip did not check out ({}). Nothing was changed in your saves.", m));
    if back.len() != entries.len() {
        return Err(bad(format!("{} entries instead of {}", back.len(), entries.len())));
    }
    for (e, (p, is_dir, d)) in back.iter().zip(entries.iter()) {
        if e.name != *p || e.is_dir != *is_dir || e.data != *d {
            return Err(bad(format!("entry {}", p)));
        }
        match to {
            Emu::Mandy => {
                let parts: Vec<&str> = e.name.split('/').collect();
                if e.is_dir || parts.len() < 5 || parts.iter().any(|x| x.is_empty() || *x == "." || *x == ".." || x.contains(':') || x.contains('\\')) {
                    return Err(bad(format!("{} is not a path Mandy's restore takes", e.name)));
                }
            }
            Emu::Victory => {
                if !e.name.starts_with("saves/") {
                    return Err(bad(format!("{} is outside saves/", e.name)));
                }
            }
        }
    }
    let (found, _) = layout::read_zip_containers(&std::fs::read(out)?)?;
    if found.containers.len() != containers.len() || !found.damaged.is_empty() {
        return Err(bad("a save in it can't be read back".into()));
    }
    Ok(())
}

/// The whole move. source: a zip or folder, or None for this PC's saves; target: a folder or a .zip name.
pub fn run(dir: Direction, source: Option<&Path>, target: &Path, log: Log) -> Result<Outcome> {
    let (from, to) = (dir.from(), dir.to());
    log(&format!("GTA VI saves: {}\n", dir.label()));
    let stories = read_stories(dir, source, log)?;
    if stories.containers.is_empty() {
        let extra = if stories.damaged.is_empty() {
            String::new()
        } else {
            format!("\n(These could not be read: {})", stories.damaged.join(", "))
        };
        return Err(Error::user(format!(
            "No {} story saves were found there.{}\n\nSave in the game first, or choose {}.",
            from.name(),
            extra,
            match from {
                Emu::Mandy => "a backup zip from the Leonida launcher (Saves > Back up)",
                Emu::Victory => "a zip made by F1 > EXPORT SAVE",
            }
        )));
    }
    log(&format!("  found {} story save(s):", stories.containers.len()));
    for c in &stories.containers {
        log(&format!("  {}  OK", c.describe()));
    }
    for d in &stories.damaged {
        log(&format!("  {}  SKIPPED: no complete copy of this save was found (was the game saving?)", d));
    }
    log("");
    let moving: BTreeSet<String> = stories.containers.iter().map(|c| c.name.clone()).collect();
    let mut all = stories.containers.clone();
    match to {
        Emu::Victory => all.extend(victory_keep(&moving, log)?),
        Emu::Mandy => {
            // Mandy keeps everything that isn't in the zip: say which of its slots get replaced
            if let Some(folder) = Emu::Mandy.save_folder() {
                let now = layout::read_folder(&folder).map(|f| f.containers).unwrap_or_default();
                let replaced: Vec<&Container> = now.iter().filter(|c| moving.contains(&c.name)).collect();
                if !replaced.is_empty() {
                    log("These Mandy saves get replaced (Mandy backs them up first):");
                    for c in replaced {
                        log(&format!("  {}", c.describe()));
                    }
                }
            }
            log("Mandy keeps your profile, game settings and the other save slots.");
        }
    }
    let out = output_path(target, dir)?;
    write_and_check(&out, to, &all)?;
    log(&format!("\nChecked: the zip reads back with every save byte for byte the same, in {}'s layout.", to.name()));
    let moved: Vec<String> = stories.containers.iter().map(|c| c.name.clone()).collect();
    log(&format!("\n{} save(s) ready for {}.", moved.len(), to.name()));
    log(&format!("\nDone! Your zip is:\n  {}\n", show_path(&out)));
    Ok(Outcome { zip: out, moved, skipped: stories.damaged })
}
