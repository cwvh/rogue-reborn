//! The player's config file: where it is, loading it, and saving it safely.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::console::Console;

const DIR: &str = "rogue-reborn";
const FILE: &str = "config.cfg";

// Returns the config's path for this platform: %APPDATA%\rogue-reborn\config.cfg on Windows,
// and $XDG_CONFIG_HOME/rogue-reborn/config.cfg or ~/.config/rogue-reborn/config.cfg elsewhere.
pub fn default_path() -> Result<PathBuf, String> {
    path_for(cfg!(windows), |name| std::env::var_os(name))
}

fn path_for(windows: bool, var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, String> {
    // An empty or relative variable counts as unset
    let dir = |name: &str| var(name).map(PathBuf::from).filter(|d| d.is_absolute());
    let base = if windows {
        dir("APPDATA").ok_or("APPDATA is not set")?
    } else {
        match dir("XDG_CONFIG_HOME") {
            Some(d) => d,
            None => dir("HOME").ok_or("neither XDG_CONFIG_HOME nor HOME is set")?.join(".config"),
        }
    };
    Ok(base.join(DIR).join(FILE))
}

pub struct ConfigFile {
    // Why there is no path, if there is none
    path: Result<PathBuf, String>,
    // The config as it was last loaded or saved, to tell whether it changed
    saved: String,
    // False when the file could not be read. Saving on exit would then replace a file that
    // was never loaded.
    autosave: bool,
}

impl ConfigFile {
    pub fn new(path: Result<PathBuf, String>) -> ConfigFile {
        ConfigFile { path, saved: String::new(), autosave: true }
    }

    // Runs the file's lines in the console. A missing file is no error. Changes made after
    // this count as unsaved.
    pub fn load<T>(&mut self, console: &mut Console<T>, t: &mut T, out: &mut Vec<String>) {
        if let Ok(path) = &self.path {
            match std::fs::read(path) {
                Ok(bytes) => console.load(t, &String::from_utf8_lossy(&bytes), &path.display().to_string(), out),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    out.push(format!("could not read the config {}: {e}. It will not be saved on exit.", path.display()));
                    self.autosave = false;
                }
            }
        }
        self.saved = console.config(t);
    }

    // Returns whether to save on exit: something changed since the file was loaded or saved,
    // and the file could be read
    pub fn unsaved<T>(&self, console: &Console<T>, t: &mut T) -> bool {
        self.autosave && console.config(t) != self.saved
    }

    pub fn save<T>(&mut self, console: &Console<T>, t: &mut T, out: &mut Vec<String>) {
        let path = match &self.path {
            Ok(path) => path,
            Err(why) => return out.push(format!("cannot save the config: {why}")),
        };
        let text = console.config(t);
        match write_safely(path, &text, |from, to| std::fs::rename(from, to)) {
            Ok(()) => {
                out.push(format!("saved the config to {}", path.display()));
                self.saved = text;
                self.autosave = true;
            }
            Err(e) => out.push(format!("could not save the config to {}: {e}", path.display())),
        }
    }
}

// Writes the text to a new file beside the config, then puts it in the config's place. The old
// file stays as it was until the new one is complete. The new file's name has the process id,
// so two clients saving at once write different files. rename replaces an existing file on
// Windows and Linux.
fn write_safely(path: &Path, text: &str, replace: impl Fn(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.new", std::process::id()));
    let temp = PathBuf::from(temp);
    // Fails if the file is there already, so a file this save did not make is never removed
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
    let written = file.write_all(text.as_bytes()).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| replace(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cvar::Cvar;

    fn path(windows: bool, vars: &[(&str, &str)]) -> Result<PathBuf, String> {
        path_for(windows, |name| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| OsString::from(v)))
    }

    #[test]
    fn the_path_follows_the_platform() {
        // An absolute path on the platform the tests run on
        let root = if cfg!(windows) { "C:\\" } else { "/" };
        let (appdata, xdg, home) = (format!("{root}appdata"), format!("{root}xdg"), format!("{root}home"));
        let all = [("APPDATA", appdata.as_str()), ("XDG_CONFIG_HOME", xdg.as_str()), ("HOME", home.as_str())];
        let under = |dir: &Path| Ok(dir.join("rogue-reborn").join("config.cfg"));
        assert_eq!(path(true, &all), under(Path::new(&appdata)));
        assert_eq!(path(false, &all), under(Path::new(&xdg)));
        assert_eq!(path(false, &[("XDG_CONFIG_HOME", ""), ("HOME", &home)]), under(&Path::new(&home).join(".config")));
        assert!(path(true, &[]).is_err());
        assert!(path(false, &[("HOME", "relative")]).is_err());
    }

    struct Game {
        sensitivity: f32,
    }

    // A console with no default bindings, since those need the game's settings
    fn console() -> (Console<Game>, Game) {
        let mut c = Console::default();
        c.add_cvar(Cvar::float("sensitivity", "degrees per cursor unit", 0.1, (0.0, 10.0), true, |g: &mut Game| &mut g.sensitivity).archived());
        (c, Game { sensitivity: 0.1 })
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rogue-reborn-config-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_save_loads_back_and_a_missing_file_is_no_error() {
        let dir = scratch("roundtrip");
        let path = dir.join("sub").join("config.cfg");
        let (mut c, mut g) = console();
        let mut file = ConfigFile::new(Ok(path.clone()));
        let mut out = Vec::new();
        file.load(&mut c, &mut g, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert!(!file.unsaved(&c, &mut g));

        let mut run = |line: &str| c.run(&mut g, line, &mut out);
        run("bind UPARROW +forward");
        run("bind R use");
        run("sensitivity 0.2");
        assert!(file.unsaved(&c, &mut g));
        file.save(&c, &mut g, &mut out);
        assert_eq!(out, [format!("saved the config to {}", path.display())]);
        assert!(!file.unsaved(&c, &mut g));

        let (mut d, mut h) = console();
        let mut out = Vec::new();
        ConfigFile::new(Ok(path)).load(&mut d, &mut h, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert_eq!(d.config(&mut h), c.config(&mut g));
        assert_eq!(h.sensitivity, 0.2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let dir = scratch("failed");
        let path = dir.join("config.cfg");
        write_safely(&path, "sensitivity 0.3\n", |from, to| std::fs::rename(from, to)).unwrap();
        // A file someone else left beside the config is not touched
        let other = dir.join("config.cfg.new");
        std::fs::write(&other, "theirs").unwrap();
        let failed = write_safely(&path, "sensitivity 0.4\n", |_, _| Err(std::io::Error::other("the disk is full")));
        assert_eq!(failed.unwrap_err().to_string(), "the disk is full");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "sensitivity 0.3\n");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "theirs");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_config_that_could_not_be_read_is_not_replaced_on_exit() {
        let dir = scratch("unreadable");
        // A folder where the file should be cannot be read as a file
        let path = dir.join("config.cfg");
        std::fs::create_dir_all(&path).unwrap();
        let (mut c, mut g) = console();
        let mut file = ConfigFile::new(Ok(path));
        let mut out = Vec::new();
        file.load(&mut c, &mut g, &mut out);
        assert!(out[0].starts_with("could not read the config"), "{out:?}");
        c.run(&mut g, "sensitivity 0.2", &mut out);
        assert!(!file.unsaved(&c, &mut g));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_a_path_it_runs_on_the_defaults_and_says_why_it_cannot_save() {
        let (mut c, mut g) = console();
        let mut file = ConfigFile::new(Err("APPDATA is not set".to_string()));
        let mut out = Vec::new();
        file.load(&mut c, &mut g, &mut out);
        assert!(out.is_empty());
        file.save(&c, &mut g, &mut out);
        assert_eq!(out, ["cannot save the config: APPDATA is not set"]);
    }
}
