//! Victory-to-Mandy.exe: the window.
//!
//!   Which way?  Mandy ➜ Victory  or  Victory ➜ Mandy
//!   1. your saves: this PC's are found by themselves (or choose a zip)
//!   2. where to save the zip (Victory: the game's Saves folder; Mandy: any folder, its backups folder is easiest)
//! Command line (no window, the log goes next to the zip):
//!   Victory-to-Mandy.exe mandy-to-victory|victory-to-mandy <zip/folder or -> <folder or .zip>

#![windows_subsystem = "windows"]

#[path = "../gui/ui.rs"]
mod ui;

use std::path::{Path, PathBuf};
use ui::{Color32, Converter, Dialogs, Done, Job, Look, Settings, Theme};
use victory_to_mandy::layout::{self, Emu, ZipKind};
use victory_to_mandy::transfer::{self, Direction};

const APP_NAME: &str = "Victory to Mandy - GTA VI saves, both ways";

struct App {
    dir: Direction,
    source: Option<String>, // None = this PC's saves
    source_text: String,
    dest: String,
    settings: Settings,
}

fn dest_key(dir: Direction) -> &'static str {
    match dir {
        Direction::MandyToVictory => "dest_to_victory",
        Direction::VictoryToMandy => "dest_to_mandy",
    }
}

/// This PC's saves of an emulator: (source for the move, text shown in step 1).
fn pc_source(emu: Emu) -> (Option<String>, String) {
    match emu.save_folder() {
        // show …\7952987A\saves, the folder people know
        Some(f) => (None, f.parent().and_then(|p| p.parent()).map(ui::norm).unwrap_or_else(|| ui::norm(&f))),
        None => (None, String::new()),
    }
}

/// The folder step 2 starts with: the one chosen last time for this direction, else the usual place.
fn default_dest(dir: Direction, settings: &Settings) -> String {
    match settings.get(dest_key(dir)) {
        s if !s.is_empty() && Path::new(&s).is_dir() => s,
        _ => transfer::default_folder(dir).map(|p| ui::norm(&p)).unwrap_or_default(),
    }
}

impl App {
    fn set_dir(&mut self, dir: Direction) {
        self.dir = dir;
        self.settings.set("direction", if dir == Direction::VictoryToMandy { "victory_to_mandy" } else { "mandy_to_victory" });
        (self.source, self.source_text) = pc_source(dir.from());
        self.dest = default_dest(dir, &self.settings);
    }

    /// Checks a chosen zip; true when it can be used for the current direction.
    fn use_source(&mut self, path: &str, d: &mut Dialogs) -> bool {
        let kind = if Path::new(path).is_dir() {
            if layout::find_save_folder(Path::new(path)).is_none() {
                d.warn(APP_NAME, "No GTA VI saves were found in that folder.");
                return false;
            }
            None
        } else {
            layout::zip_kind(Path::new(path))
        };
        let from = self.dir.from();
        match kind {
            Some(ZipKind::Ps5) => {
                d.warn(
                    APP_NAME,
                    "That zip is a PS5 save. This app moves saves between Victory and Mandy.\n\nFor PS5 saves, use gta6-ps5-to-victory (github.com/Noamb15/gta6-ps5-to-victory).",
                );
                return false;
            }
            Some(ZipKind::Victory) if from == Emu::Mandy => {
                d.warn(
                    APP_NAME,
                    "That zip is a Victory save (made by F1 › EXPORT SAVE), not a Mandy save.\n\nFor Mandy ➜ Victory, choose a backup zip from the Leonida launcher (Saves › Back up).\nTo move this Victory save to Mandy, pick \"Victory ➜ Mandy\" at the top first.",
                );
                return false;
            }
            Some(ZipKind::Mandy) if from == Emu::Victory => {
                d.warn(
                    APP_NAME,
                    "That zip is a Mandy save backup, not a Victory save.\n\nFor Victory ➜ Mandy, choose a zip made by F1 › EXPORT SAVE in the game.\nTo move this Mandy save to Victory, pick \"Mandy ➜ Victory\" at the top first.",
                );
                return false;
            }
            Some(ZipKind::Unknown) => {
                d.warn(APP_NAME, "That zip doesn't hold GTA VI saves from Victory or Mandy.");
                return false;
            }
            _ => {}
        }
        self.source = Some(path.to_string());
        self.source_text = path.to_string();
        self.settings.set("source_dir", &ui::dir_of(path));
        true
    }

    fn pick_source(&mut self, d: &mut Dialogs) -> bool {
        loop {
            let start = match self.settings.get("source_dir") {
                s if !s.is_empty() => s,
                _ => match self.dir {
                    Direction::MandyToVictory => layout::mandy_backups_folder().map(|p| ui::norm(&p)).unwrap_or_else(ui::downloads),
                    Direction::VictoryToMandy => transfer::default_folder(Direction::MandyToVictory).map(|p| ui::norm(&p)).unwrap_or_else(ui::downloads),
                },
            };
            let title = match self.dir {
                Direction::MandyToVictory => "Step 1 of 2: choose a Mandy save backup zip (Leonida launcher › Saves › Back up)",
                Direction::VictoryToMandy => "Step 1 of 2: choose a Victory save zip (made by the in-game F1 menu › EXPORT SAVE)",
            };
            let Some(p) = d.open_zip(title, &start) else {
                return false;
            };
            if self.use_source(&p, d) {
                return true;
            }
        }
    }

    fn pick_dest(&mut self, d: &mut Dialogs) -> bool {
        let start = if !self.dest.is_empty() { self.dest.clone() } else { ui::downloads() };
        let title = match self.dir {
            Direction::MandyToVictory => "Step 2 of 2: where to save? Choose your game's Saves folder (next to game_scarlett_master.exe)",
            Direction::VictoryToMandy => "Step 2 of 2: where to save the zip for Mandy?",
        };
        let Some(mut p) = d.folder(title, &start) else {
            return false;
        };
        if Path::new(&p).join("game_scarlett_master.exe").is_file() {
            p = ui::norm(&Path::new(&p).join("Saves")); // the game folder was chosen: use its Saves folder
        }
        self.settings.set(dest_key(self.dir), &p);
        self.dest = p;
        true
    }
}

impl Converter for App {
    fn look(&self) -> Look {
        let steps = match self.dir {
            Direction::MandyToVictory => vec![
                (
                    "Your Mandy saves",
                    "Found on this PC by themselves. To use a backup zip instead (Leonida launcher › Saves › Back up), use the Choose... button.",
                ),
                (
                    "Save it in",
                    "Your game's Saves folder, next to game_scarlett_master.exe (the game folder works too). Victory's F1 › IMPORT SAVE lists the zips there.",
                ),
            ],
            Direction::VictoryToMandy => vec![
                (
                    "Your Victory saves",
                    "Found on this PC by themselves. To use a zip instead (in the game: F1 › EXPORT SAVE), use the Choose... button.",
                ),
                (
                    "Save it in",
                    "Any folder. Mandy's save-backups folder is the easiest: the launcher's Saves › Restore … opens there.",
                ),
            ],
        };
        Look {
            window_title: APP_NAME,
            title: "Move your GTA VI saves between Victory and Mandy",
            subtitle: "Works both ways: moves your GTA VI saves from Victory to Mandy, or from Mandy to Victory.",
            chip: "WORKS BOTH WAYS ⇄",
            banner: Some((
                "✓  NO KEYS, NO DECRYPTION",
                "Victory and Mandy keep GTA VI saves in the same format, so your story saves are copied byte for byte. Only the zip around them changes. The emulator you move to keeps its own profile and game settings.",
                false,
            )),
            go_text: "Move saves",
            steps,
            options: vec![(
                "Which way?",
                "Pick where your saves are now and where you want to play.",
                vec!["Victory ➜ Mandy", "Mandy ➜ Victory"],
            )],
            icon: include_bytes!("../../assets/app.rgba"),
            theme: Theme {
                background: include_bytes!("../../assets/dusk-bg.png"),
                header: include_bytes!("../../assets/dusk-header.png"),
                card: Color32::from_rgba_unmultiplied(18, 8, 42, 215),
                card_line: Color32::from_rgba_unmultiplied(25, 230, 193, 105),
                done_line: Color32::from_rgb(0xFF, 0x4F, 0xA3),
                badge: Color32::from_rgb(0x12, 0xA8, 0x93),
                done_badge: Color32::from_rgb(0xD6, 0x2D, 0x8C),
                field: Color32::from_rgba_unmultiplied(6, 2, 18, 190),
                field_line: Color32::from_rgba_unmultiplied(25, 230, 193, 60),
                button: Color32::from_rgba_unmultiplied(25, 230, 193, 45),
                button_line: Color32::from_rgb(0x19, 0xE6, 0xC1),
                go: (Color32::from_rgb(0x19, 0xC8, 0xC1), Color32::from_rgb(0xFF, 0x4F, 0xA3)),
                chip: (Color32::from_rgba_unmultiplied(25, 230, 193, 50), Color32::from_rgb(0x19, 0xE6, 0xC1), Color32::from_rgb(0xD8, 0xFF, 0xF6)),
                subtitle: Color32::from_rgb(0xE8, 0xF8, 0xFF),
                hint: Color32::from_rgb(0xC8, 0xC8, 0xEC),
                link: Color32::from_rgb(0x8C, 0xF5, 0xE0),
                footer: Color32::from_rgba_unmultiplied(8, 3, 24, 215),
            },
        }
    }
    fn values(&self) -> Vec<String> {
        vec![self.source_text.clone(), self.dest.clone()]
    }
    fn choose(&mut self, i: usize, d: &mut Dialogs) -> bool {
        if i == 0 { self.pick_source(d) } else { self.pick_dest(d) }
    }
    fn first_run(&mut self, d: &mut Dialogs) -> bool {
        // nothing is asked when the window opens; scripted tests use their answers and convert (except the
        // real-click tests, which keep the window open for the mouse)
        if d.test.as_ref().map(|t| t.stay_open).unwrap_or(true) {
            return false;
        }
        (!self.source_text.is_empty() || self.pick_source(d)) && (!self.dest.is_empty() || self.pick_dest(d))
    }
    fn on_drop(&mut self, path: &str, d: &mut Dialogs) {
        // a dropped zip picks the direction by itself
        match layout::zip_kind(Path::new(path)) {
            Some(ZipKind::Mandy) if self.dir != Direction::MandyToVictory => self.set_dir(Direction::MandyToVictory),
            Some(ZipKind::Victory) if self.dir != Direction::VictoryToMandy => self.set_dir(Direction::VictoryToMandy),
            _ => {}
        }
        self.use_source(path, d);
    }
    fn ready(&self) -> Option<String> {
        if self.source_text.is_empty() {
            return Some(match self.dir {
                Direction::MandyToVictory => "No Mandy saves on this PC: choose a backup zip from the Leonida launcher › Saves › Back up (step 1).".into(),
                Direction::VictoryToMandy => "No Victory saves on this PC: choose a zip made by F1 › EXPORT SAVE (step 1).".into(),
            });
        }
        if self.dest.is_empty() {
            return Some(match self.dir {
                Direction::MandyToVictory => "Choose where to save the zip: your game's Saves folder (step 2).".into(),
                Direction::VictoryToMandy => "Choose where to save the zip (step 2).".into(),
            });
        }
        None
    }
    fn job(&self) -> Job {
        let (dir, source, dest) = (self.dir, self.source.clone().map(PathBuf::from), PathBuf::from(&self.dest));
        Box::new(move |log| transfer::run(dir, source.as_deref(), &dest, log).map(|o| (o.zip, o.moved.len(), o.skipped)))
    }
    fn option(&self, _i: usize) -> usize {
        (self.dir == Direction::MandyToVictory) as usize
    }
    fn set_option(&mut self, _i: usize, choice: usize) {
        self.set_dir(if choice == 1 { Direction::MandyToVictory } else { Direction::VictoryToMandy });
    }
    fn success(&self, done: &Done) -> (String, Vec<(String, bool, Option<Color32>)>) {
        let n = done.1;
        let (main, more) = self.dir.next_steps();
        let nice = |s: &str| s.replace(" > ", " › ").replace("Restore ...", "Restore …");
        let mut next = vec![(nice(main), true, None), (nice(more), false, None)];
        if !done.2.is_empty() {
            next.push((format!("Left out, could not be read (see details): {}", done.2.join(", ")), true, None));
        }
        (format!("✓  {} save{} ready for {}", n, if n == 1 { "" } else { "s" }, self.dir.to().name()), next)
    }
}

fn parse_dir(s: &str) -> Option<Direction> {
    match s.to_lowercase().as_str() {
        "mandy-to-victory" => Some(Direction::MandyToVictory),
        "victory-to-mandy" => Some(Direction::VictoryToMandy),
        _ => None,
    }
}

const USAGE: &str = "Victory to Mandy: GTA VI saves, both ways between Victory and Mandy (Leonida launcher)

  Victory-to-Mandy.exe mandy-to-victory [Mandy backup zip / folder, or - for this PC] [where to save: folder or .zip]
  Victory-to-Mandy.exe victory-to-mandy [Victory export zip / folder, or - for this PC] [where to save: folder or .zip]

Without a source (or with -), this PC's saves are used. Without a place to save, the usual one is used:
  mandy-to-victory: your game's Saves folder (from the Leonida launcher's game folder), else this folder
  victory-to-mandy: Mandy's save-backups folder (where Saves > Restore opens), else this folder
The messages are shown here and saved as victory-to-mandy.log next to the zip.
Run it without anything after the name (or double-click it) to get the window.
";

/// The app is a window program: to show text in the terminal it was started from, it joins that terminal.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

/// Command-line mode: no window. Returns the exit code (0 done, 1 a problem you can fix, 2 something else).
fn command_line(args: &[String]) -> i32 {
    attach_console();
    println!();
    let Some(dir) = parse_dir(&args[0]).filter(|_| args.len() <= 3) else {
        print!("{}", USAGE);
        return 2;
    };
    let source = args.get(1).filter(|s| s.as_str() != "-").map(PathBuf::from);
    let target = args.get(2).map(PathBuf::from).unwrap_or_else(|| {
        transfer::default_folder(dir).unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    });
    let target_text = ui::norm(&target);
    let job: Job = Box::new(move |log| {
        let mut both = |s: &str| {
            println!("{}", s);
            log(s);
        };
        let o = transfer::run(dir, source.as_deref(), &target, &mut both)?;
        let (main, more) = dir.next_steps();
        both(&format!("{}\n{}", main, more));
        if !o.skipped.is_empty() {
            both(&format!("\nLeft out, could not be read: {}", o.skipped.join(", ")));
        }
        Ok((o.zip, o.moved.len(), o.skipped))
    });
    ui::headless("victory-to-mandy.log", &target_text, job)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| parse_dir(a).is_some() || a.starts_with('-') || a == "help").unwrap_or(false) {
        std::process::exit(command_line(&args));
    }
    let settings = Settings::load("settings.json");
    let dir = if settings.get("direction") == "mandy_to_victory" { Direction::MandyToVictory } else { Direction::VictoryToMandy };
    let (source, source_text) = pc_source(dir.from());
    let dest = default_dest(dir, &settings);
    let mut app = App { dir, source, source_text, dest, settings };
    if let Some(p) = args.first().filter(|p| Path::new(p).exists()) {
        // a zip was dropped onto the .exe: it picks the direction by itself
        match layout::zip_kind(Path::new(p)) {
            Some(ZipKind::Mandy) => app.set_dir(Direction::MandyToVictory),
            Some(ZipKind::Victory) => app.set_dir(Direction::VictoryToMandy),
            _ => {}
        }
        if matches!(layout::zip_kind(Path::new(p)), Some(ZipKind::Mandy | ZipKind::Victory)) {
            app.source = Some(ui::norm(Path::new(p)));
            app.source_text = ui::norm(Path::new(p));
        }
    }
    let _ = ui::run(app);
}
