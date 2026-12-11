// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading and writing profile.toml and config.toml.
//!
//! Both are untrusted input. Reading never fails: a value that cannot be
//! used is reported and replaced by its default, and a file that cannot be
//! parsed at all leaves every setting in it at the default. Writing keeps
//! the user's comments, order and layout, changes only values that differ,
//! and adds missing settings with their help as a comment.

use crate::settings::{FileKind, Kind, SPECS, Section, Settings, Spec, Value, round_to, spec};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table};

/// The file format written now. Files without a `format` key are version
/// 0: config.toml before the profile existed, with an [observer] table.
pub const FORMAT: i64 = 1;

/// Settings that once existed. Read without complaint and dropped when
/// the file is next written.
const RETIRED: &[&str] = &["you.age"];

fn retired(table: &str, key: &str) -> bool {
    RETIRED.iter().any(|path| path.split_once('.') == Some((table, key)))
}

/// What reading a file found.
#[derive(Debug, Default)]
pub struct ReadReport {
    /// Values that could not be used as written, in plain words.
    pub problems: Vec<String>,
    /// The file could not be parsed; every setting in it is the default.
    pub unreadable: bool,
    /// A version 0 config.toml gave the home site, which now belongs in
    /// profile.toml.
    pub migrated_home: bool,
}

/// Reads one file's text into `settings`, which keeps its value for
/// anything the file leaves out.
pub fn read(kind: FileKind, text: &str, settings: &mut Settings) -> ReadReport {
    let file = kind.file_name();
    let mut report = ReadReport::default();
    let doc = match text.parse::<DocumentMut>() {
        Ok(doc) => doc,
        Err(e) => {
            let reason = e.to_string();
            let reason = reason.lines().find(|l| !l.trim().is_empty()).unwrap_or("not TOML").trim();
            report.problems.push(format!("{file} cannot be read ({reason}); its settings are at their defaults"));
            report.unreadable = true;
            return report;
        }
    };
    match doc.get("format").map(|item| item.as_integer()) {
        None | Some(Some(FORMAT)) => {}
        Some(Some(n)) if n > FORMAT => report.problems.push(format!(
            "{file} was written by a newer Hipparchus (format {n}); settings this version does not know are ignored"
        )),
        Some(_) => report.problems.push(format!("{file}: format should be {FORMAT}")),
    }
    if kind == FileKind::Config
        && let Some(observer) = doc.get("observer").and_then(Item::as_table_like)
    {
        for (old, new) in [
            ("name", "home.name"),
            ("latitude", "home.latitude"),
            ("longitude", "home.longitude"),
            ("elevation", "home.elevation"),
        ] {
            if let (Some(item), Some(spec)) = (observer.get(old), spec(new)) {
                apply(spec, item, settings, &mut report.problems);
            }
        }
        report.migrated_home = true;
    }
    for (key, item) in doc.iter() {
        if key == "format" || (kind == FileKind::Config && key == "observer") {
            continue;
        }
        let Some(section) = Section::from_key(key).filter(|s| s.file() == kind) else {
            let hint = match Section::from_key(key) {
                Some(s) => format!(" (it belongs in {})", s.file().file_name()),
                None => String::new(),
            };
            report.problems.push(format!("{file}: [{key}] is not a section Hipparchus knows{hint}; ignored"));
            continue;
        };
        let Some(table) = item.as_table_like() else {
            report.problems.push(format!("{file}: {key} should be a [{key}] section; ignored"));
            continue;
        };
        for (name, item) in table.iter() {
            match SPECS.iter().find(|s| s.section.key() == section.key() && s.file() == kind && s.key == name) {
                Some(spec) => apply(spec, item, settings, &mut report.problems),
                None if retired(key, name) => {}
                None => {
                    report.problems.push(format!("{file}: {key}.{name} is not a setting Hipparchus knows; ignored"))
                }
            }
        }
    }
    report
}

fn value_of(item: &Item) -> Option<Value> {
    match item.as_value()? {
        toml_edit::Value::Boolean(b) => Some(Value::Bool(*b.value())),
        toml_edit::Value::Integer(i) => Some(Value::Number(*i.value() as f64)),
        toml_edit::Value::Float(f) => Some(Value::Number(*f.value())),
        toml_edit::Value::String(s) => Some(Value::Text(s.value().clone())),
        _ => None,
    }
}

fn apply(spec: &Spec, item: &Item, settings: &mut Settings, problems: &mut Vec<String>) {
    let Some(value) = value_of(item) else {
        problems.push(format!("{} has the wrong kind of value; using the default", spec.path()));
        return;
    };
    match spec.validate(value) {
        Ok((value, note)) => {
            (spec.set)(settings, value);
            problems.extend(note);
        }
        Err(e) => problems.push(format!("{e}; using the default")),
    }
}

/// The TOML for a setting's value: whole numbers as integers, others
/// rounded to the setting's decimals.
fn toml_value(spec: &Spec, value: &Value) -> toml_edit::Value {
    match (value, &spec.kind) {
        (Value::Bool(b), _) => (*b).into(),
        (Value::Number(x), Kind::Number(n)) if n.decimals == 0 => (x.round() as i64).into(),
        (Value::Number(x), Kind::Number(n)) => round_to(*x, n.decimals).into(),
        (Value::Number(x), _) => (*x).into(),
        (Value::Text(t), _) => t.as_str().into(),
    }
}

/// Help text as `# ` comment lines, wrapped at 76 columns.
fn comment(text: &str) -> String {
    let mut out = String::new();
    let mut line = String::from("#");
    for word in text.split_whitespace() {
        if line.len() + 1 + word.len() > 76 && line.len() > 1 {
            out.push_str(&line);
            out.push('\n');
            line = String::from("#");
        }
        line.push(' ');
        line.push_str(word);
    }
    out.push_str(&line);
    out.push('\n');
    out
}

/// The text of one file holding `settings`. `base` is the file as it is
/// now: its comments and layout are kept, and only values that differ are
/// rewritten. Without a base (or if it cannot be parsed) a fresh file is
/// made, every setting commented with its help.
pub fn write(kind: FileKind, base: Option<&str>, settings: &Settings) -> String {
    let fresh = || {
        let mut doc = DocumentMut::new();
        doc.insert("format", toml_edit::value(FORMAT));
        if let Some(mut key) = doc.as_table_mut().key_mut("format") {
            key.leaf_decor_mut().set_prefix(format!(
                "{}\n# The layout of this file. Hipparchus updates it when needed.\n",
                kind.header()
            ));
        }
        doc
    };
    let mut doc = base.and_then(|t| t.parse::<DocumentMut>().ok()).unwrap_or_else(fresh);
    if doc.get("format").and_then(Item::as_integer) != Some(FORMAT) {
        doc.insert("format", toml_edit::value(FORMAT));
    }
    if kind == FileKind::Config {
        // Version 0 kept the home site here; it now lives in profile.toml.
        doc.remove("observer");
    }
    for section in Section::ALL.into_iter().filter(|s| s.file() == kind) {
        if !doc.get(section.key()).is_some_and(Item::is_table) {
            let mut table = Table::new();
            table.decor_mut().set_prefix(format!("\n# {}\n", section.table_title()));
            doc.insert(section.key(), Item::Table(table));
        }
        let Some(table) = doc.get_mut(section.key()).and_then(Item::as_table_mut) else { continue };
        let gone: Vec<String> =
            table.iter().map(|(k, _)| k.to_string()).filter(|k| retired(section.key(), k)).collect();
        for key in gone {
            table.remove(&key);
        }
        for spec in SPECS.iter().filter(|s| s.section == section) {
            let wanted = (spec.get)(settings);
            match table.get_mut(spec.key) {
                Some(item) => {
                    let same = value_of(item)
                        .and_then(|v| spec.validate(v).ok())
                        .is_some_and(|(v, note)| note.is_none() && v == wanted);
                    if !same {
                        let decor = item.as_value().map(|v| v.decor().clone());
                        let mut new = toml_value(spec, &wanted);
                        if let Some(decor) = decor {
                            *new.decor_mut() = decor;
                        }
                        *item = Item::Value(new);
                    }
                }
                None => {
                    table.insert(spec.key, Item::Value(toml_value(spec, &wanted)));
                    if let Some(mut key) = table.key_mut(spec.key) {
                        key.leaf_decor_mut().set_prefix(comment(spec.help));
                    }
                }
            }
        }
    }
    doc.to_string()
}

/// Both files as read at start, and what was found.
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// Everything that could not be used as written, in plain words.
    pub problems: Vec<String>,
    /// The text of each file as read (None if missing or unreadable), the
    /// base for keeping its comments when it is written again.
    pub texts: [Option<String>; 2],
    /// Files to keep a copy of (.bak) before they are first overwritten,
    /// because some of what they hold could not be used.
    pub keep_copy: [bool; 2],
    /// The files should be written now: a version 0 config.toml was read,
    /// and its home site belongs in profile.toml.
    pub needs_save: bool,
}

fn index(kind: FileKind) -> usize {
    match kind {
        FileKind::Profile => 0,
        FileKind::Config => 1,
    }
}

/// Reads both files from `dir`. Missing files are fine: everything they
/// would hold stays at its default.
pub fn load(dir: &Path) -> Loaded {
    let mut settings = Settings::default();
    let mut problems = Vec::new();
    let mut texts = [None, None];
    let mut keep_copy = [false, false];
    let mut needs_save = false;
    // Config first, so a version 0 home site gives way to the profile's.
    for kind in [FileKind::Config, FileKind::Profile] {
        let path = dir.join(kind.file_name());
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let report = read(kind, &text, &mut settings);
                needs_save |= report.migrated_home;
                keep_copy[index(kind)] = !report.problems.is_empty();
                texts[index(kind)] = (!report.unreadable).then_some(text);
                problems.extend(report.problems);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                problems.push(format!("{} cannot be opened ({e}); its settings are at their defaults", path.display()))
            }
        }
    }
    Loaded { settings, problems, texts, keep_copy, needs_save }
}

/// Writes whichever of the two files differ from `written` (their text as
/// last read or written), keeping a .bak copy first where `keep_copy`
/// says so. Updates `written` and `keep_copy`.
pub fn save(
    dir: &Path,
    settings: &Settings,
    written: &mut [Option<String>; 2],
    keep_copy: &mut [bool; 2],
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for kind in FileKind::ALL {
        let i = index(kind);
        let path = dir.join(kind.file_name());
        // The file on disk is the base, so comments added since are kept.
        let on_disk = std::fs::read_to_string(&path).ok();
        let base = on_disk.as_deref().or(written[i].as_deref());
        let text = write(kind, base, settings);
        if on_disk.as_deref() == Some(text.as_str()) {
            written[i] = Some(text);
            continue;
        }
        if keep_copy[i] && path.exists() {
            let backup = path.with_extension("toml.bak");
            std::fs::copy(&path, &backup).map_err(|e| format!("cannot keep a copy as {}: {e}", backup.display()))?;
            keep_copy[i] = false;
        }
        write_atomic(&path, &text)?;
        written[i] = Some(text);
    }
    Ok(())
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let temp: PathBuf = path.with_extension("toml.new");
    std::fs::write(&temp, text).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

/// Puts config.toml back to its defaults, keeping the old one as
/// config.toml.bak. The profile is left alone. Returns the file's path.
pub fn reset_config(dir: &Path) -> Result<PathBuf, String> {
    let path = dir.join(FileKind::Config.file_name());
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    if path.exists() {
        let backup = path.with_extension("toml.bak");
        std::fs::rename(&path, &backup).map_err(|e| format!("cannot keep a copy as {}: {e}", backup.display()))?;
    }
    write_atomic(&path, &write(FileKind::Config, None, &Settings::default()))?;
    Ok(path)
}

/// docs/settings.md: every setting, from the declarations.
pub fn reference() -> String {
    let mut out = String::from(
        "<!--\nCopyright (C) 2026 Shreyas\nSPDX-License-Identifier: GPL-3.0-or-later\n-->\n\n\
         # Settings reference\n\n\
         Every setting Hipparchus has, as kept in its two files in the settings\n\
         folder (`%APPDATA%\\Hipparchus` on Windows, `~/.config/hipparchus` on\n\
         Linux, `~/Library/Application Support/Hipparchus` on macOS, or\n\
         `HIPPARCHUS_CONFIG_DIR`). Each can also be changed in the app, under\n\
         Settings. This page is generated from the declarations in\n\
         `crates/sky-ui/src/settings.rs`; a test fails if it falls out of date.\n\n\
         - `profile.toml` is your profile: who you are, where you observe from,\n  \
         your sky and eyes, and how numbers are written. It stays on your\n  \
         computer, and is kept apart so that `config.toml` can be shared\n  \
         without your name, place or age.\n\
         - `config.toml` is what the sky shows and how the interface behaves.\n\n\
         A file can leave out any setting; the default is used. A value that\n\
         cannot be used is reported when Hipparchus starts and replaced by its\n\
         default, and the file is copied to `.toml.bak` before it is next\n\
         written. `hipparchus --reset-ui` puts `config.toml` back to its\n\
         defaults and leaves the profile alone.\n",
    );
    for kind in FileKind::ALL {
        out.push_str(&format!("\n## {}\n", kind.file_name()));
        for section in Section::ALL.into_iter().filter(|s| s.file() == kind) {
            out.push_str(&format!("\n### [{}] {}\n\n", section.key(), section.title()));
            out.push_str("| Setting | Default | Values | What it does |\n|---|---|---|---|\n");
            for spec in SPECS.iter().filter(|s| s.section == section) {
                let default = match spec.default_value() {
                    Value::Bool(b) => format!("`{b}`"),
                    Value::Text(t) if t.is_empty() => "empty".to_string(),
                    Value::Text(t) => format!("`\"{t}\"`"),
                    v => format!("`{}`", toml_value(spec, &v)),
                };
                let values = match &spec.kind {
                    Kind::Toggle => "`true` or `false`".to_string(),
                    Kind::Number(n) => {
                        let unit = match n.unit {
                            crate::settings::Unit::Degrees
                            | crate::settings::Unit::Latitude
                            | crate::settings::Unit::Longitude => " degrees",
                            crate::settings::Unit::Height => " metres",
                            crate::settings::Unit::Years => " years",
                            _ => "",
                        };
                        let range = format!("{} to {}{unit}", n.min, n.max);
                        match n.optional {
                            Some(_) => format!("{range}, or 0 for not given"),
                            None => range,
                        }
                    }
                    Kind::Text { max_chars, .. } => format!("text, up to {max_chars} characters"),
                    Kind::Choice(options) => {
                        options.iter().map(|(k, label)| format!("`\"{k}\"` ({label})")).collect::<Vec<_>>().join(", ")
                    }
                    Kind::TimeZone => "`\"system\"`, or a time zone such as `\"Europe/London\"`".to_string(),
                };
                out.push_str(&format!(
                    "| `{}` {} | {default} | {values} | {} |\n",
                    spec.key,
                    spec.label,
                    spec.help.replace('|', "\\|")
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_new(kind: FileKind, text: &str) -> (Settings, ReadReport) {
        let mut s = Settings::default();
        let report = read(kind, text, &mut s);
        (s, report)
    }

    #[test]
    fn fresh_files_round_trip() {
        let mut s = Settings::default();
        s.profile.you.name = "Ada \"the observer\"".into();
        s.profile.home.find_at_start = true;
        s.sound.volume = 0.25;
        s.profile.home.latitude = -33.8568;
        s.profile.formats.clock = crate::settings::ClockStyle::H12;
        s.display.star_saturation = 0.35;
        s.interface.scale = crate::settings::InterfaceScale::P125;
        let mut back = Settings::default();
        for kind in FileKind::ALL {
            let text = write(kind, None, &s);
            assert!(text.contains("format = 1"), "{text}");
            let report = read(kind, &text, &mut back);
            assert!(report.problems.is_empty(), "{:?}\n{text}", report.problems);
        }
        assert_eq!(back, s);
        // Each file holds only its own settings.
        let profile = write(FileKind::Profile, None, &s);
        assert!(profile.contains("[home]") && !profile.contains("[display]"));
        assert!(!profile.contains("star_saturation"));
        assert!(write(FileKind::Config, None, &s).contains("star_saturation = 0.35"));
    }

    #[test]
    fn writing_keeps_comments_and_changes_only_what_differs() {
        let base = "format = 1\n\n# my notes\n[display]\nground = false   # I like it off\nstar_brightness = 1.5\n";
        let (mut s, report) = read_new(FileKind::Config, base);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert!(!s.display.ground);
        s.display.star_brightness = 2.0;
        let text = write(FileKind::Config, Some(base), &s);
        assert!(
            text.contains("# my notes\n[display]\nground = false   # I like it off\nstar_brightness = 2.0"),
            "{text}"
        );
        assert!(text.contains("# Lines joining the stars"), "missing settings come with their help: {text}");
        assert_eq!(read_new(FileKind::Config, &text).0, s);
        // Writing again changes nothing.
        assert_eq!(write(FileKind::Config, Some(&text), &s), text);
    }

    #[test]
    fn bad_values_fall_back_to_defaults_and_are_reported() {
        let text = "[display]\nground = \"yes\"\nstar_brightness = 99\nsparkle = true\n[home]\nlatitude = 10.0\n[wobble]\nx = 1\n";
        let (s, report) = read_new(FileKind::Config, text);
        assert!(s.display.ground, "default kept");
        assert_eq!(s.display.star_brightness, 4.0, "clamped");
        assert_eq!(s.profile.home.latitude, Settings::default().profile.home.latitude, "wrong file");
        let all = report.problems.join("\n");
        assert_eq!(report.problems.len(), 5, "{all}");
        for words in [
            "display.ground should be true or false",
            "outside 0.25 to 4",
            "display.sparkle",
            "belongs in profile.toml",
            "[wobble]",
        ] {
            assert!(all.contains(words), "{words}: {all}");
        }
    }

    #[test]
    fn retired_settings_are_dropped_quietly() {
        let old = "[you]\nname = \"Ada\"\nage = 52   # no longer asked\nexperience = \"expert\"\n";
        let (s, report) = read_new(FileKind::Profile, old);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
        assert_eq!(s.profile.you.name, "Ada");
        let text = write(FileKind::Profile, Some(old), &s);
        assert!(!text.contains("age = ") && text.contains("experience = \"expert\""), "{text}");
    }

    #[test]
    fn unreadable_files_change_nothing() {
        for text in ["[display\nground = true", "ground = = 1", "\u{0}\u{1}", "[display]\nground = true\n[display]\n"] {
            let (s, report) = read_new(FileKind::Config, text);
            assert!(report.unreadable, "{text:?}");
            assert_eq!(s, Settings::default());
        }
        let (_, report) = read_new(FileKind::Profile, "format = 7\n");
        assert!(report.problems[0].contains("newer Hipparchus"));
    }

    #[test]
    fn version_0_moves_the_observer_to_the_profile() {
        let old = "[observer]\nname = \"Paranal\"\nlatitude = -24.6272\nlongitude = -70.4042\nelevation = 2635.0\n\n[display]\nground = false\n";
        let (s, report) = read_new(FileKind::Config, old);
        assert!(report.migrated_home && report.problems.is_empty(), "{:?}", report.problems);
        assert_eq!(s.profile.home.name, "Paranal");
        assert_eq!(s.profile.home.elevation, 2635.0);
        assert!(!s.display.ground);
        let config = write(FileKind::Config, Some(old), &s);
        assert!(!config.contains("observer") && config.contains("format = 1"), "{config}");
        assert!(write(FileKind::Profile, None, &s).contains("name = \"Paranal\""));
    }

    #[test]
    fn load_and_save_through_a_folder() {
        let dir = std::env::temp_dir().join(format!("hipparchus-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "[observer]\nname = \"Paranal\"\n[display]\nground = 3\n").unwrap();

        let loaded = load(&dir);
        assert_eq!(loaded.settings.profile.home.name, "Paranal");
        assert_eq!(loaded.problems.len(), 1, "{:?}", loaded.problems);
        assert!(loaded.needs_save);
        let (mut written, mut keep) = (loaded.texts.clone(), loaded.keep_copy);
        assert_eq!(keep, [false, true]);
        save(&dir, &loaded.settings, &mut written, &mut keep).unwrap();
        assert!(dir.join("config.toml.bak").exists(), "the file with a bad value is kept");
        assert!(dir.join("profile.toml").exists());
        let again = load(&dir);
        assert!(again.problems.is_empty(), "{:?}", again.problems);
        assert_eq!(again.settings, loaded.settings);

        assert!(reset_config(&dir).unwrap().exists());
        assert_eq!(load(&dir).settings.profile.home.name, "Paranal", "the profile survives a reset");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reference_is_current() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/settings.md");
        let wanted = reference();
        if std::env::var_os("HIPPARCHUS_BLESS").is_some() {
            std::fs::write(&path, &wanted).unwrap();
        }
        let have = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        assert!(
            have == wanted,
            "docs/settings.md is out of date: run `HIPPARCHUS_BLESS=1 cargo test -p sky-ui reference_is_current`"
        );
    }
}
