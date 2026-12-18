// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update check, when the user allows it (Settings, Interface, "Tell
//! me about updates", or the setup's last step). It asks github.com in
//! the background at most once a day, keeps what it learnt in
//! `updates.toml` in the settings folder, and tells the user each new
//! version, and the star pack they chose once it is ready, once.

use sky_net::updates::{self, Latest, MEMORY_FILE, Memory, News, Version};
use sky_ui::chrome;
use sky_ui::settings::StarPack;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{SystemTime, UNIX_EPOCH};

/// Something new, as the card shows it, and where its key leads.
pub struct Card {
    pub shown: chrome::News,
    pub url: String,
    news: News,
}

pub struct Updates {
    dir: PathBuf,
    memory: Memory,
    current: Version,
    /// Installed from the Microsoft Store, which updates it.
    store: bool,
    pending: Option<Receiver<Result<Latest, updates::Error>>>,
    /// A check was started this run, so a failure is not retried until
    /// the next start.
    tried: bool,
    /// Why the last check this run failed.
    failed: Option<String>,
    /// What to tell the user, until they close it.
    pub card: Option<Card>,
}

/// True when this copy was installed from the Microsoft Store: it runs
/// inside an MSIX package, and the Store delivers its updates, so the
/// update check is not offered.
pub fn from_store() -> bool {
    #[cfg(windows)]
    {
        windows::ApplicationModel::Package::Current().is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Updates {
    /// Reads what earlier checks learnt from the settings folder.
    pub fn new(dir: PathBuf) -> Self {
        let memory = std::fs::read_to_string(dir.join(MEMORY_FILE)).map(|t| Memory::parse(&t)).unwrap_or_default();
        Self {
            dir,
            memory,
            current: Version::current(),
            store: from_store(),
            pending: None,
            tried: false,
            failed: None,
            card: None,
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Starts a check in the background if the user allows it, this build
    /// can, and the last one is a day old or more. Called every frame; it
    /// starts at most one check a run.
    pub fn start_if_due(&mut self, allowed: bool) {
        if !allowed || !updates::SUPPORTED || self.store || self.tried || !self.memory.due(now()) {
            return;
        }
        self.tried = true;
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("update check".into()).spawn(move || {
            // The window may have closed by the time an answer comes.
            let _ = tx.send(updates::check());
        });
        match spawned {
            Ok(_) => self.pending = Some(rx),
            Err(e) => self.failed = Some(e.to_string()),
        }
    }

    /// Takes the answer, once it has come: remembers it, and makes a card
    /// for anything new. `pack` is the star pack the user wants.
    pub fn poll(&mut self, pack: StarPack) {
        let Some(rx) = &self.pending else { return };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(updates::Error::Network("the check stopped".into())),
        };
        self.pending = None;
        match answer {
            Ok(latest) => {
                self.memory.checked = Some(now());
                self.memory.latest = Some(latest.version.to_string());
                self.save();
                let news = News::of(&latest, &self.current, pack.key(), &self.memory);
                if !news.is_empty() {
                    self.card = Some(card(news, &latest.version, &self.current));
                }
            }
            Err(e) => {
                eprintln!("update check: {e}");
                self.failed = Some(e.to_string());
            }
        }
    }

    /// The card was closed, or its key followed: what it told is not told
    /// again.
    pub fn told(&mut self) {
        let Some(card) = self.card.take() else { return };
        if let Some(version) = &card.news.version {
            self.memory.told = Some(version.to_string());
        }
        if let Some(pack) = card.news.pack {
            self.memory.told_packs.push(pack);
        }
        self.save();
    }

    /// A line for the About panel: what the last check found, or why
    /// there is none.
    pub fn status(&self, allowed: bool) -> String {
        if self.store {
            return "Installed from the Microsoft Store, which keeps it up to date.".into();
        }
        if !updates::SUPPORTED {
            return "This build does not check for updates; the releases are listed below.".into();
        }
        if !allowed {
            return "Not checking for updates. To be told when one is out, turn on Tell me when updates are out \
                    in Settings, Interface."
                .into();
        }
        if self.busy() {
            return format!("Checking {} for updates.", updates::HOST);
        }
        if let Some(why) = &self.failed {
            return format!("The update check failed: {why}. It tries again at the next start.");
        }
        match self.memory.latest.as_deref().and_then(Version::parse) {
            Some(latest) if latest > self.current => {
                format!("Hipparchus {latest} is out; you have {}.", self.current)
            }
            Some(_) => "This is the newest version, as of the last daily check.".into(),
            None => "Checking for updates once a day, when Hipparchus starts.".into(),
        }
    }

    fn save(&self) {
        let path = self.dir.join(MEMORY_FILE);
        let partial = self.dir.join(format!("{MEMORY_FILE}.partial"));
        let written = std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(&partial, self.memory.write()))
            .and_then(|()| std::fs::rename(&partial, &path));
        if let Err(e) = written {
            eprintln!("update check: could not write {}: {e}", path.display());
        }
    }
}

/// How the card words `news`.
fn card(news: News, latest: &Version, current: &Version) -> Card {
    let pack = news.pack.as_deref().map(|key| {
        StarPack::OPTIONS.iter().find(|(k, _)| *k == key).map_or(key.to_string(), |(_, label)| label.to_string())
    });
    let (title, detail, key) = match (&news.version, &pack) {
        (Some(v), Some(pack)) => (
            format!("Hipparchus {v} is out, with the {pack} star pack"),
            format!("You have {current}. Its release page says what is new, and has the downloads."),
            "What's new",
        ),
        (Some(v), None) => (
            format!("Hipparchus {v} is out"),
            format!("You have {current}. Its release page says what is new, and has the installer."),
            "What's new",
        ),
        (None, Some(pack)) => (
            format!("The {pack} star pack is ready"),
            "The star pack you chose. Its release page has the download.".to_string(),
            "Get it",
        ),
        (None, None) => (String::new(), String::new(), ""),
    };
    Card { shown: chrome::News { title, detail, key: key.into() }, url: latest.page(), news }
}

/// A card for screenshots of the interface (`--open news`).
pub fn sample() -> Card {
    let current = Version::current();
    let next = Version { major: current.major, minor: current.minor + 1, patch: 0, pre: None };
    card(News { version: Some(next.clone()), pack: None }, &next, &current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_says_what_is_new() {
        let v = |t: &str| Version::parse(t).expect("a version");
        let both = card(News { version: Some(v("0.2.0")), pack: Some("extended".into()) }, &v("0.2.0"), &v("0.1.0"));
        assert_eq!(both.shown.title, "Hipparchus 0.2.0 is out, with the Extended star pack");
        assert_eq!(both.url, "https://github.com/Shreyas-154/Hipparchus/releases/tag/v0.2.0");
        let pack = card(News { version: None, pack: Some("deep".into()) }, &v("0.2.0"), &v("0.2.0"));
        assert_eq!(pack.shown.title, "The Deep star pack is ready");
        assert_eq!(pack.shown.key, "Get it");
    }

    /// Closing the card is remembered on disk, and a later start does not
    /// tell it again.
    #[test]
    fn what_was_told_is_remembered() {
        let dir = std::env::temp_dir().join(format!("hipparchus-updates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut first = Updates::new(dir.clone());
        assert!(first.memory.due(now()));
        let v = |t: &str| Version::parse(t).expect("a version");
        first.card = Some(card(News { version: Some(v("9.0.0")), pack: None }, &v("9.0.0"), &first.current));
        first.memory.checked = Some(now());
        first.told();
        assert!(first.card.is_none());
        let again = Updates::new(dir.clone());
        assert_eq!(again.memory.told.as_deref(), Some("9.0.0"));
        assert!(!again.memory.due(now()), "checked just now");
        let latest = Latest { version: v("9.0.0"), packs: vec![] };
        assert!(News::of(&latest, &again.current, "base", &again.memory).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
