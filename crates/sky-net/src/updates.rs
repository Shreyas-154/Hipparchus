// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! The update check: once a day, if the user allows it, ask GitHub which
//! version of Hipparchus is newest and which star packs are ready.
//!
//! It reads `latest.toml`, a few lines the release workflow attaches to
//! each published release, from the newest release's downloads. The
//! request carries the version the user has in its User-Agent, and
//! nothing else about them: no identifier, no cookies, nothing stored by
//! the HTTP cache. Nothing is downloaded or installed; the app only says
//! that something new is there, with a link to its release page.

use std::cmp::Ordering;
use std::fmt;
use std::time::Duration;

/// Where the releases are, for people and for the check.
pub const RELEASES: &str = "https://github.com/Shreyas-154/Hipparchus/releases";
/// What the check reads: `latest.toml` of the newest published release
/// (GitHub redirects this to the file itself; drafts are never "latest").
pub const LATEST: &str = "https://github.com/Shreyas-154/Hipparchus/releases/latest/download/latest.toml";
/// The host the check contacts, for the interface to name.
pub const HOST: &str = "github.com";
/// How old the last check may be before the next start asks again: a
/// little under a day, so a daily start at about the same time checks.
pub const EVERY: Duration = Duration::from_secs(20 * 3600);
/// How long the check may take before it gives up.
const TIMEOUT: Duration = Duration::from_secs(15);

/// True where this build can check: Windows, which the releases are for.
pub const SUPPORTED: bool = cfg!(windows);

/// A version number: major.minor.patch, with an optional pre-release
/// part after a hyphen ("0.1.0-dev"), compared as semantic versions are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub pre: Option<String>,
}

impl Version {
    /// Reads "1.2.3" or "1.2.3-rc.1", with or without a leading "v".
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        if text.is_empty() || text.len() > 40 {
            return None;
        }
        let (numbers, pre) = match text.split_once('-') {
            Some((numbers, pre)) => (numbers, Some(pre)),
            None => (text, None),
        };
        let mut parts = numbers.split('.').map(|n| {
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            n.parse::<u32>().ok()
        });
        let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        let pre = match pre {
            Some(pre) => {
                let fine = pre.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()));
                if !fine {
                    return None;
                }
                Some(pre.to_string())
            }
            None => None,
        };
        Some(Version { major, minor, patch, pre })
    }

    /// This program's own version.
    pub fn current() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version { major: 0, minor: 0, patch: 0, pre: None })
    }

    /// The release page of this version: what is new, and its downloads.
    pub fn page(&self) -> String {
        format!("{RELEASES}/tag/v{self}")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)).then_with(|| {
            match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                // A release comes after its own pre-releases.
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => compare_pre(a, b),
            }
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Pre-release parts, dot by dot: numbers by value and before words,
/// words alphabetically, and a shorter list first when all else is equal.
fn compare_pre(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// What the newest release says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub version: Version,
    /// The star packs ready to download, by their settings key
    /// ("extended", "deep").
    pub packs: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this build does not check for updates")]
    Unsupported,
    #[error("no answer from {HOST} within {} seconds", TIMEOUT.as_secs())]
    TimedOut,
    #[error("{HOST} answered with something too large to be the version file")]
    TooLarge,
    #[error("{HOST} answered over a connection that was not secure")]
    NotSecure,
    #[error("{HOST} could not be reached ({0})")]
    Network(String),
    /// GitHub answered, but not with the file: 404 until a release with
    /// one is published.
    #[error("{HOST} answered {0} instead of the version file")]
    Status(u16),
    #[error("the version file could not be read ({0})")]
    Unreadable(String),
}

/// Reads `latest.toml`: a version, and optionally the star packs ready.
pub fn parse_latest(text: &str) -> Result<Latest, Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let doc: toml_edit::DocumentMut =
        text.parse().map_err(|e: toml_edit::TomlError| Error::Unreadable(e.to_string()))?;
    let version = doc
        .get("version")
        .and_then(|v| v.as_str())
        .and_then(Version::parse)
        .ok_or_else(|| Error::Unreadable("no version in it".into()))?;
    let packs = doc
        .get("packs")
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str())
                .filter(|key| !key.is_empty() && key.len() <= 24 && key.bytes().all(|b| b.is_ascii_lowercase()))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Ok(Latest { version, packs })
}

/// Asks GitHub what the newest release is. Blocks for up to about half a
/// minute: call it away from the window's thread.
pub fn check() -> Result<Latest, Error> {
    parse_latest(&fetch(LATEST)?)
}

/// What the check remembers between starts, in `updates.toml` in the
/// settings folder: when it last asked, and what it has already told the
/// user about, so each new thing is said once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// When it last had an answer, seconds since 1970 (UTC).
    pub checked: Option<i64>,
    /// The newest version that answer named.
    pub latest: Option<String>,
    /// The newest version it has told the user about.
    pub told: Option<String>,
    /// The star packs it has told the user are ready.
    pub told_packs: Vec<String>,
}

/// The file `Memory` is kept in, in the settings folder.
pub const MEMORY_FILE: &str = "updates.toml";

impl Memory {
    /// Reads it; anything unreadable is forgotten, which only means a
    /// check or a notice comes again.
    pub fn parse(text: &str) -> Memory {
        let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else { return Memory::default() };
        Memory {
            checked: doc.get("checked").and_then(|v| v.as_integer()),
            latest: doc.get("latest").and_then(|v| v.as_str()).map(str::to_string),
            told: doc.get("told").and_then(|v| v.as_str()).map(str::to_string),
            told_packs: doc
                .get("told_packs")
                .and_then(|v| v.as_array())
                .map(|list| list.iter().filter_map(|v| v.as_str()).map(str::to_string).collect())
                .unwrap_or_default(),
        }
    }

    pub fn write(&self) -> String {
        let mut doc = toml_edit::DocumentMut::new();
        if let Some(checked) = self.checked {
            doc["checked"] = toml_edit::value(checked);
        }
        if let Some(latest) = &self.latest {
            doc["latest"] = toml_edit::value(latest.as_str());
        }
        if let Some(told) = &self.told {
            doc["told"] = toml_edit::value(told.as_str());
        }
        if !self.told_packs.is_empty() {
            doc["told_packs"] =
                toml_edit::value(self.told_packs.iter().map(String::as_str).collect::<toml_edit::Array>());
        }
        format!(
            "# Hipparchus's update check: when it last asked {HOST}, and what it has\n\
             # already told you about. Delete this file to be told again.\n{doc}"
        )
    }

    /// True if a check is due at `now` (seconds since 1970): never asked,
    /// asked `EVERY` ago or more, or the clock has gone back since.
    pub fn due(&self, now: i64) -> bool {
        match self.checked {
            None => true,
            Some(then) => now < then || now - then >= EVERY.as_secs() as i64,
        }
    }
}

/// What to tell the user after an answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// A newer version than this one, not told before.
    pub version: Option<Version>,
    /// The star pack the user wants, newly ready.
    pub pack: Option<String>,
}

impl News {
    /// What is new in `latest` for someone running `current` who wants
    /// `pack` (its settings key), given what `memory` has told them.
    pub fn of(latest: &Latest, current: &Version, pack: &str, memory: &Memory) -> News {
        let told = memory.told.as_deref().and_then(Version::parse);
        let version =
            (latest.version > *current && told.is_none_or(|t| latest.version > t)).then(|| latest.version.clone());
        let pack =
            (pack != "base" && latest.packs.iter().any(|p| p == pack) && !memory.told_packs.iter().any(|p| p == pack))
                .then(|| pack.to_string());
        News { version, pack }
    }

    pub fn is_empty(&self) -> bool {
        self.version.is_none() && self.pack.is_none()
    }
}

#[cfg(windows)]
fn fetch(url: &str) -> Result<String, Error> {
    use std::time::Instant;
    use windows::Foundation::Uri;
    use windows::Web::Http::Filters::{
        HttpBaseProtocolFilter, HttpCacheReadBehavior, HttpCacheWriteBehavior, HttpCookieUsageBehavior,
    };
    use windows::Web::Http::{HttpClient, HttpCompletionOption};
    use windows::core::HSTRING;

    /// The most the check reads; `latest.toml` is a few hundred bytes.
    const MAX_BYTES: u64 = 16 * 1024;
    let network = |e: windows::core::Error| Error::Network(e.message().trim().trim_end_matches('.').to_string());
    let deadline = Instant::now() + TIMEOUT;
    // Waits for an operation until the deadline, then cancels it.
    macro_rules! wait {
        ($op:expr) => {{
            let op = $op.map_err(network)?;
            // AsyncStatus 0 is Started: still running.
            while op.Status().map_err(network)?.0 == 0 {
                if Instant::now() >= deadline {
                    let _ = op.Cancel();
                    return Err(Error::TimedOut);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            op.GetResults().map_err(network)?
        }};
    }

    // Fresh from the server every time, stored nowhere, with no cookies.
    let filter = HttpBaseProtocolFilter::new().map_err(network)?;
    let cache = filter.CacheControl().map_err(network)?;
    cache.SetReadBehavior(HttpCacheReadBehavior::MostRecent).map_err(network)?;
    cache.SetWriteBehavior(HttpCacheWriteBehavior::NoCache).map_err(network)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies).map_err(network)?;
    let client = HttpClient::Create(&filter).map_err(network)?;
    let agent = format!("Hipparchus/{}", env!("CARGO_PKG_VERSION"));
    client
        .DefaultRequestHeaders()
        .and_then(|h| h.UserAgent())
        .and_then(|u| u.TryParseAdd(&HSTRING::from(agent)))
        .map_err(network)?;

    let uri = Uri::CreateUri(&HSTRING::from(url)).map_err(network)?;
    let response = wait!(client.GetWithOptionAsync(&uri, HttpCompletionOption::ResponseHeadersRead));
    let status = response.StatusCode().map_err(network)?.0;
    if !(200..300).contains(&status) {
        return Err(Error::Status(u16::try_from(status).unwrap_or(0)));
    }
    // GitHub redirects to where the file is kept: that too must be https.
    let secure = response
        .RequestMessage()
        .and_then(|m| m.RequestUri())
        .and_then(|u| u.SchemeName())
        .is_ok_and(|scheme| scheme.to_string().eq_ignore_ascii_case("https"));
    if !secure {
        return Err(Error::NotSecure);
    }
    let content = response.Content().map_err(network)?;
    let length = content.Headers().and_then(|h| h.ContentLength()).and_then(|l| l.Value()).ok();
    if length.is_some_and(|l| l > MAX_BYTES) {
        return Err(Error::TooLarge);
    }
    let text = wait!(content.ReadAsStringAsync()).to_string();
    if text.len() as u64 > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(text)
}

#[cfg(not(windows))]
fn fetch(_url: &str) -> Result<String, Error> {
    Err(Error::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).expect("a version")
    }

    #[test]
    fn versions_read_and_compare() {
        assert_eq!(v("v0.2.0"), Version { major: 0, minor: 2, patch: 0, pre: None });
        assert_eq!(v("1.10.3-rc.2").to_string(), "1.10.3-rc.2");
        for bad in ["", "1.2", "1.2.3.4", "1..3", "1.2.x", "1.2.3-", "1.2.3-a..b", "1.2.3-a b", "-1.2.3"] {
            assert!(Version::parse(bad).is_none(), "{bad:?}");
        }
        let order = [
            "0.1.0-dev",
            "0.1.0",
            "0.1.1",
            "0.2.0-alpha",
            "0.2.0-alpha.1",
            "0.2.0-alpha.beta",
            "0.2.0-rc.2",
            "0.2.0-rc.10",
            "0.2.0",
            "0.10.0",
            "1.0.0",
        ];
        for pair in order.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
        }
        assert!(Version::parse(env!("CARGO_PKG_VERSION")).is_some(), "this program's version reads");
        assert_eq!(v("0.3.1").page(), format!("{RELEASES}/tag/v0.3.1"));
    }

    #[test]
    fn the_version_file_reads() {
        let latest = parse_latest(
            "\u{feff}# The newest release.\nversion = \"0.2.0\"\npacks = [\"extended\", \"Deep\", \"../x\", 3]\n",
        )
        .expect("reads");
        assert_eq!(latest.version, v("0.2.0"));
        assert_eq!(latest.packs, ["extended"], "only plain pack keys are kept");
        assert_eq!(parse_latest("version = \"0.2.0\"").expect("reads").packs, Vec::<String>::new());
        assert!(parse_latest("version = \"soon\"").is_err());
        assert!(parse_latest("<html>Not Found</html>").is_err());
    }

    #[test]
    fn the_memory_round_trips_and_says_when_to_check() {
        let memory = Memory {
            checked: Some(1_800_000_000),
            latest: Some("0.2.1".into()),
            told: Some("0.2.0".into()),
            told_packs: vec!["extended".into()],
        };
        assert_eq!(Memory::parse(&memory.write()), memory);
        assert_eq!(Memory::parse("not toml at all ["), Memory::default());
        let day = EVERY.as_secs() as i64;
        assert!(Memory::default().due(0));
        assert!(!memory.due(1_800_000_000 + day - 1));
        assert!(memory.due(1_800_000_000 + day));
        assert!(memory.due(1_799_999_000), "the clock went back");
    }

    #[test]
    fn news_is_told_once() {
        let latest = Latest { version: v("0.2.0"), packs: vec!["extended".into()] };
        let mut memory = Memory::default();
        let news = News::of(&latest, &v("0.1.0"), "extended", &memory);
        assert_eq!(news, News { version: Some(v("0.2.0")), pack: Some("extended".into()) });
        memory.told = Some("0.2.0".into());
        memory.told_packs.push("extended".into());
        assert!(News::of(&latest, &v("0.1.0"), "extended", &memory).is_empty(), "told already");
        assert!(News::of(&latest, &v("0.2.0"), "deep", &Memory::default()).is_empty(), "up to date; deep not ready");
        assert!(News::of(&latest, &v("0.3.0-dev"), "base", &Memory::default()).is_empty(), "newer here; base included");
        let newer = Latest { version: v("0.3.0"), packs: vec![] };
        assert_eq!(News::of(&newer, &v("0.1.0"), "extended", &memory).version, Some(v("0.3.0")), "a newer one is told");
    }
}
