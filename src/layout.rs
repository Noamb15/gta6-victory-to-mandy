//! The save layout both emulators share, where each one keeps it on this PC, and reading save containers
//! from a folder or a zip.
//!
//! A container is one folder `<Name>~<FNV-1a 64 of Name>` with version folders `v1`, `v2`, ...; the newest
//! complete version is the save. Each version holds:
//!   0         the "Save Game Data" (the game's ASAV file)
//!   1         the 296-byte "Save Game Header" (sizes, time, title and checksums of file 0)
//!   manifest  u32-length-prefixed strings: name, display name, "Save Game Data", "Save Game Header"
//! Victory (victory-hle xgamesave.rs) and Mandy (leonida-hle xgamesave.rs) write exactly the same files.

use crate::{Error, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const TITLE_ID: &str = "7952987A";
/// The one player both emulators use.
pub const USER: &str = "0009000000000001";
/// GTA VI's service configuration id (the folder under the user).
pub const SCID: &str = "00000000-0000-0000-0000-00007952987a";

pub fn fnv1a64(text: &str) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for c in text.bytes() {
        h = (h ^ c as u64).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

/// The folder name of a container ("SARC0000~f3a9b4e1a0576c96").
pub fn slot_folder(name: &str) -> String {
    format!("{}~{:016x}", name, fnv1a64(name))
}

pub fn build_manifest(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for s in [name, name, "Save Game Data", "Save Game Header"] {
        out.extend_from_slice(&(s.len() as u32).to_le_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    out
}

fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Jenkins one-at-a-time over *signed* bytes (the game's checksum).
fn joaat_signed(data: &[u8], seed: u32) -> u32 {
    let mut x = seed;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

/// The 296-byte "Save Game Header" (file '1') that belongs to the data file f0. Only used to check that a
/// version is complete and its files belong together: the files themselves are always copied unchanged.
pub fn build_header_file(f0: &[u8]) -> Vec<u8> {
    let mut f1 = vec![0u8; 0x128];
    put_u32(&mut f1, 0x00, 6);
    put_u32(&mut f1, 0x04, f0.len() as u32);
    put_u32(&mut f1, 0x08, joaat_signed(f0, 0));
    f1[0x10..0x18].copy_from_slice(&f0[0x20..0x28]); // timestamp
    f1[0x18..0x1C].copy_from_slice(&f0[0x154..0x158]); // slot info
    f1[0x1C..0x20].copy_from_slice(&f0[0x18..0x1C]); // compressed size
    f1[0x20..0x24].copy_from_slice(&f0[0x1C..0x20]); // decompressed size
    f1[0x24..0x124].copy_from_slice(&f0[0x28..0x128]); // title (UTF-16)
    let mut h = 0u32;
    for (a, b) in [(0x10, 0x18), (0x24, 0x124), (0x18, 0x1C), (0x1C, 0x20), (0x20, 0x24), (0x08, 0x0C)] {
        h = joaat_signed(&f1[a..b], h);
    }
    put_u32(&mut f1, 0x0C, h);
    f1
}

/// True when a version's files are all there and belong together.
pub fn is_complete(name: &str, files: &BTreeMap<String, Vec<u8>>) -> bool {
    match (files.get("0"), files.get("1"), files.get("manifest")) {
        (Some(f0), Some(f1), Some(m)) => f0.len() >= 0x170 && f0.starts_with(b"ASAV") && *f1 == build_header_file(f0) && *m == build_manifest(name),
        _ => false,
    }
}

/// "v12" -> 12
pub fn version_number(v: &str) -> Option<u64> {
    v.strip_prefix('v').filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) && !d.starts_with('0'))?.parse().ok()
}

/// One save container: its newest complete version.
#[derive(Clone, Debug)]
pub struct Container {
    /// the container's name ("SARC0000", "Player", "SettingsProfileSettings")
    pub name: String,
    /// "v7"
    pub version: String,
    /// file name ("0", "1", "manifest") -> bytes, exactly as the emulator wrote them
    pub files: BTreeMap<String, Vec<u8>>,
}

impl Container {
    pub fn folder(&self) -> String {
        slot_folder(&self.name)
    }
    /// A story save ("SARC0000" ...): the saves this tool moves.
    pub fn is_story(&self) -> bool {
        is_story(&self.name)
    }
    /// The save's title as the game shows it ("Afternoon Delight").
    pub fn title(&self) -> String {
        let Some(f0) = self.files.get("0").filter(|f| f.len() >= 0x128) else { return String::new() };
        let units: Vec<u16> = f0[0x28..0x128].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let s: String = char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')).collect();
        s.split('\0').next().unwrap_or("").to_string()
    }
    /// When the game made the save, as local time ("2026-11-30 16:21").
    pub fn when(&self) -> String {
        use chrono::TimeZone;
        let Some(f0) = self.files.get("0").filter(|f| f.len() >= 0x28) else { return String::new() };
        let ts = u64::from_le_bytes(f0[0x20..0x28].try_into().unwrap());
        chrono::Local.timestamp_opt(ts as i64, 0).single().map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
    }
    /// One line for the log: "SARC0000  v1  2026-11-30 16:21  Afternoon Delight".
    pub fn describe(&self) -> String {
        format!("{:<9} {:<4} {}  {}", self.name, self.version, self.when(), self.title())
    }
}

pub fn is_story(name: &str) -> bool {
    name.starts_with("SARC")
}

/// The game settings container: each emulator keeps its own, so it is never moved.
pub fn is_settings(name: &str) -> bool {
    name.starts_with("SettingsProfileSettings")
}

// ---------------------------------------------------------------------------------------------
// The two emulators
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emu {
    /// VIctory: F1 > IMPORT SAVE takes a zip with paths that start with "saves/"
    Victory,
    /// Mandy (Leonida launcher): Saves > Restore takes a zip with paths that start at the user folder
    Mandy,
}

impl Emu {
    pub fn name(self) -> &'static str {
        match self {
            Emu::Victory => "Victory",
            Emu::Mandy => "Mandy",
        }
    }
    pub fn other(self) -> Emu {
        match self {
            Emu::Victory => Emu::Mandy,
            Emu::Mandy => Emu::Victory,
        }
    }
    /// The emulator's GTA VI save folder on this PC (…\saves\<user>\<scid>), or None.
    pub fn save_folder(self) -> Option<PathBuf> {
        let base = match self {
            Emu::Victory => victory_data_dir()?,
            Emu::Mandy => mandy_data_dir()?,
        };
        let folder = base.join(TITLE_ID).join("saves").join(USER).join(SCID);
        folder.is_dir().then_some(folder)
    }
}

fn env_path(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Victory's data folder (…\victory\data). A set VICTORY_DATA_DIR or VICTORY_HOME wins over the default
/// %LOCALAPPDATA%\victory, like in Victory itself.
pub fn victory_data_dir() -> Option<PathBuf> {
    if let Some(d) = env_path("VICTORY_DATA_DIR") {
        return Some(d);
    }
    if let Some(h) = env_path("VICTORY_HOME") {
        return Some(h.join("data"));
    }
    Some(env_path("LOCALAPPDATA")?.join("victory").join("data"))
}

/// The Leonida launcher's settings (%APPDATA%\Leonida\launcher.json): (game folder, data folder), "" when unset.
fn launcher_settings() -> (String, String) {
    let Some(path) = env_path("APPDATA").map(|a| a.join("Leonida").join("launcher.json")) else { return Default::default() };
    let v: serde_json::Value = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    (s("game_dir"), s("data_dir"))
}

/// Mandy's data root (…\Leonida\d3d12): the launcher's "Data folder" setting, else the default.
pub fn mandy_root() -> Option<PathBuf> {
    let (_, data) = launcher_settings();
    if !data.is_empty() {
        return Some(PathBuf::from(data));
    }
    Some(env_path("LOCALAPPDATA")?.join("Leonida").join("d3d12"))
}

/// Mandy's data folder (<root>\data). A set LEONIDA_DATA_DIR wins, like in Mandy's runtime.
pub fn mandy_data_dir() -> Option<PathBuf> {
    if let Some(d) = env_path("LEONIDA_DATA_DIR") {
        return Some(d);
    }
    Some(mandy_root()?.join("data"))
}

/// The folder the launcher's Saves > Restore window opens in (Mandy's save backups), if it exists.
pub fn mandy_backups_folder() -> Option<PathBuf> {
    let f = mandy_root()?.join("save-backups");
    f.is_dir().then_some(f)
}

/// The game folder (with game_scarlett_master.exe) the Leonida launcher uses, if it is set and there.
pub fn launcher_game_folder() -> Option<PathBuf> {
    let (game, _) = launcher_settings();
    let g = PathBuf::from(game);
    g.join("game_scarlett_master.exe").is_file().then_some(g)
}

/// The container folder (…\saves\<user>\<scid>) inside a chosen folder: the folder itself, or its saves
/// folder somewhere below (Victory's or Mandy's data folder, a "saves" folder, an unzipped zip ...).
pub fn find_save_folder(dir: &Path) -> Option<PathBuf> {
    let has_containers = |d: &Path| {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().any(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false) && e.file_name().to_string_lossy().contains('~')))
            .unwrap_or(false)
    };
    let tail = |d: &Path| d.join(USER).join(SCID);
    [
        dir.to_path_buf(),
        tail(dir),
        tail(&dir.join("saves")),
        tail(&dir.join(TITLE_ID).join("saves")),
        tail(&dir.join("data").join(TITLE_ID).join("saves")),
    ]
    .into_iter()
    .find(|d| d.is_dir() && has_containers(d))
}

// ---------------------------------------------------------------------------------------------
// Reading containers
// ---------------------------------------------------------------------------------------------

/// What was found: the good containers, and the folders that had no complete version.
#[derive(Default, Debug)]
pub struct Found {
    pub containers: Vec<Container>,
    pub damaged: Vec<String>,
}

/// Every container in a save folder (…\saves\<user>\<scid>), newest complete version of each.
/// The game may be saving right now, so an unfinished newest version is tried again for a moment; then
/// the previous complete version is used.
pub fn read_folder(folder: &Path) -> Result<Found> {
    read_folder_with(folder, 4, std::time::Duration::from_millis(500))
}

pub fn read_folder_with(folder: &Path, tries: usize, wait: std::time::Duration) -> Result<Found> {
    let mut slots: Vec<String> = std::fs::read_dir(folder)?
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains('~') && !n.ends_with(".gone") && !n.ends_with(".new"))
        .collect();
    slots.sort();
    let mut found = Found::default();
    for slot in slots {
        let name = slot.split('~').next().unwrap_or("").to_string();
        if slot != slot_folder(&name) {
            found.damaged.push(slot);
            continue;
        }
        let mut versions: Vec<(u64, String)> = std::fs::read_dir(folder.join(&slot))?
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter_map(|e| {
                let v = e.file_name().to_string_lossy().to_string();
                Some((version_number(&v)?, v))
            })
            .collect();
        versions.sort_by(|a, b| b.0.cmp(&a.0));
        let mut got = None;
        'versions: for (i, (_, ver)) in versions.iter().enumerate() {
            let attempts = if i == 0 { tries.max(1) } else { 1 };
            for attempt in 0..attempts {
                let mut files = BTreeMap::new();
                if let Ok(rd) = std::fs::read_dir(folder.join(&slot).join(ver)) {
                    for e in rd.flatten() {
                        if e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                            if let Ok(b) = std::fs::read(e.path()) {
                                files.insert(e.file_name().to_string_lossy().to_string(), b);
                            }
                        }
                    }
                }
                if is_complete(&name, &files) {
                    got = Some(Container { name: name.clone(), version: ver.clone(), files });
                    break 'versions;
                }
                if attempt + 1 < attempts {
                    std::thread::sleep(wait);
                }
            }
        }
        match got {
            Some(c) => found.containers.push(c),
            None => found.damaged.push(name),
        }
    }
    Ok(found)
}

/// What kind of zip it is, from its entry names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZipKind {
    /// paths start with "saves/": Victory's F1 > EXPORT SAVE (or an import zip for Victory)
    Victory,
    /// paths start at the user folder: a Mandy backup (Leonida launcher > Saves > Back up)
    Mandy,
    /// a PS5 save (sdimg_ folders)
    Ps5,
    Unknown,
}

pub fn zip_kind_of(names: &[String]) -> ZipKind {
    if names.iter().any(|n| n.contains("sdimg_")) {
        return ZipKind::Ps5;
    }
    let container_file = |n: &str| {
        let p: Vec<&str> = n.split('/').collect();
        p.len() >= 3 && version_number(p[p.len() - 2]).is_some() && p[p.len() - 3].contains('~')
    };
    if names.iter().any(|n| n.starts_with("saves/") && container_file(n)) {
        ZipKind::Victory
    } else if names.iter().any(|n| n.split('/').count() >= 5 && container_file(n)) {
        ZipKind::Mandy
    } else {
        ZipKind::Unknown
    }
}

/// A quick look at a zip on disk (None when it can't be read as a zip).
pub fn zip_kind(path: &Path) -> Option<ZipKind> {
    let data = std::fs::read(path).ok()?;
    let names: Vec<String> = crate::files::read_zip(&data).ok()?.into_iter().map(|e| e.name).collect();
    Some(zip_kind_of(&names))
}

/// Every container in a zip, newest complete version of each. Works for Victory exports and Mandy backups
/// (and for an unzipped copy of either inside another folder level): only the last three parts of each path
/// (<container folder>/v<N>/<file>) are used.
pub fn read_zip_containers(data: &[u8]) -> Result<(Found, ZipKind)> {
    let entries = crate::files::read_zip(data)?;
    let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
    let kind = zip_kind_of(&names);
    // (container folder) -> (version number, version) -> files
    let mut by_slot: BTreeMap<String, BTreeMap<u64, (String, BTreeMap<String, Vec<u8>>)>> = BTreeMap::new();
    for e in entries {
        if e.is_dir {
            continue;
        }
        let parts: Vec<&str> = e.name.split('/').collect();
        if parts.len() < 3 {
            continue;
        }
        let (slot, ver, file) = (parts[parts.len() - 3], parts[parts.len() - 2], parts[parts.len() - 1]);
        let Some(n) = version_number(ver) else { continue };
        if !slot.contains('~') {
            continue;
        }
        by_slot.entry(slot.to_string()).or_default().entry(n).or_insert_with(|| (ver.to_string(), BTreeMap::new())).1.insert(file.to_string(), e.data);
    }
    let mut found = Found::default();
    for (slot, versions) in by_slot {
        let name = slot.split('~').next().unwrap_or("").to_string();
        if slot != slot_folder(&name) {
            found.damaged.push(slot);
            continue;
        }
        match versions.into_iter().rev().find(|(_, (_, files))| is_complete(&name, files)) {
            Some((_, (version, files))) => found.containers.push(Container { name, version, files }),
            None => found.damaged.push(name),
        }
    }
    Ok((found, kind))
}

/// Reads the containers of a source: a zip, or a folder that holds a save folder somewhere.
pub fn read_source(path: &Path) -> Result<(Found, Option<ZipKind>, PathBuf)> {
    if path.is_dir() {
        let folder = find_save_folder(path).ok_or_else(|| {
            Error::user(format!(
                "No GTA VI save folders were found in:\n  {}\n\nChoose the zip you got from Victory (F1 > EXPORT SAVE) or from the\nLeonida launcher (Saves > Back up).",
                crate::show_path(path)
            ))
        })?;
        return Ok((read_folder(&folder)?, None, folder));
    }
    if !path.exists() {
        return Err(Error::user(format!("Not found: {}", crate::show_path(path))));
    }
    let data = std::fs::read(path)?;
    if !crate::files::is_zip(&data) {
        return Err(Error::user(format!("Not a zip file: {}", crate::show_path(path))));
    }
    let (found, kind) = read_zip_containers(&data)?;
    Ok((found, Some(kind), path.to_path_buf()))
}
