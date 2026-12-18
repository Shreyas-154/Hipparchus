// Copyright (C) 2026 Shreyas
// SPDX-License-Identifier: GPL-3.0-or-later

//! Galaxies, clusters and nebulae: deepsky.tsv, made by the pipeline from
//! OpenNGC, with a few small galaxies round the Milky Way it leaves out
//! (docs/skydata-format.md).

/// The file in the sky-data folder.
pub const DEEPSKY_FILE: &str = "deepsky.tsv";

/// The columns, in order, as the header line names them.
const COLUMNS: [&str; 15] = [
    "id",
    "type",
    "ra",
    "dec",
    "major",
    "minor",
    "pa",
    "vmag",
    "bmag",
    "surface",
    "hubble",
    "constellation",
    "messier",
    "names",
    "aliases",
];

/// More objects than this and the file is refused: OpenNGC has 14,000.
const MAX_OBJECTS: usize = 200_000;

/// What kind of object, from OpenNGC's type codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeepSkyKind {
    Galaxy,
    GalaxyPair,
    GalaxyTriplet,
    GalaxyGroup,
    OpenCluster,
    GlobularCluster,
    Association,
    ClusterNebula,
    PlanetaryNebula,
    Nebula,
    HiiRegion,
    EmissionNebula,
    ReflectionNebula,
    SupernovaRemnant,
    DarkNebula,
    Star,
    DoubleStar,
    Other,
}

/// The chart symbol an object is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// An ellipse at the galaxy's size and tilt.
    Galaxy,
    /// A dashed circle.
    OpenCluster,
    /// A circle with a cross.
    GlobularCluster,
    /// A square.
    Nebula,
    /// A small circle with four ticks.
    PlanetaryNebula,
    /// A small diamond, for anything else.
    Other,
}

impl DeepSkyKind {
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "G" => Self::Galaxy,
            "GPair" => Self::GalaxyPair,
            "GTrpl" => Self::GalaxyTriplet,
            "GGroup" => Self::GalaxyGroup,
            "OCl" => Self::OpenCluster,
            "GCl" => Self::GlobularCluster,
            "*Ass" => Self::Association,
            "Cl+N" => Self::ClusterNebula,
            "PN" => Self::PlanetaryNebula,
            "Neb" => Self::Nebula,
            "HII" => Self::HiiRegion,
            "EmN" => Self::EmissionNebula,
            "RfN" => Self::ReflectionNebula,
            "SNR" => Self::SupernovaRemnant,
            "DrkN" => Self::DarkNebula,
            "*" => Self::Star,
            "**" => Self::DoubleStar,
            "Other" => Self::Other,
            _ => return None,
        })
    }

    /// What it is, in a few plain words.
    pub fn words(self) -> &'static str {
        match self {
            Self::Galaxy => "galaxy",
            Self::GalaxyPair => "pair of galaxies",
            Self::GalaxyTriplet => "group of three galaxies",
            Self::GalaxyGroup => "group of galaxies",
            Self::OpenCluster => "open star cluster",
            Self::GlobularCluster => "globular star cluster",
            Self::Association => "star association",
            Self::ClusterNebula => "star cluster with nebula",
            Self::PlanetaryNebula => "planetary nebula",
            Self::Nebula => "nebula",
            Self::HiiRegion => "glowing gas cloud (H II region)",
            Self::EmissionNebula => "emission nebula",
            Self::ReflectionNebula => "reflection nebula",
            Self::SupernovaRemnant => "supernova remnant",
            Self::DarkNebula => "dark nebula",
            Self::Star => "star",
            Self::DoubleStar => "double star",
            Self::Other => "object",
        }
    }

    pub fn symbol(self) -> Symbol {
        match self {
            Self::Galaxy | Self::GalaxyPair | Self::GalaxyTriplet | Self::GalaxyGroup => Symbol::Galaxy,
            Self::OpenCluster | Self::Association => Symbol::OpenCluster,
            Self::GlobularCluster => Symbol::GlobularCluster,
            Self::ClusterNebula
            | Self::Nebula
            | Self::HiiRegion
            | Self::EmissionNebula
            | Self::ReflectionNebula
            | Self::SupernovaRemnant
            | Self::DarkNebula => Symbol::Nebula,
            Self::PlanetaryNebula => Symbol::PlanetaryNebula,
            Self::Star | Self::DoubleStar | Self::Other => Symbol::Other,
        }
    }
}

/// A galaxy, cluster or nebula.
#[derive(Clone, Debug, PartialEq)]
pub struct DeepSky {
    /// "NGC 224", "IC 434", "Mel 22".
    pub id: String,
    pub kind: DeepSkyKind,
    /// Unit vector toward it, ICRS (J2000).
    pub dir: [f32; 3],
    /// Major and minor axes in arcminutes; 0 when unknown.
    pub major: f32,
    pub minor: f32,
    /// Position angle of the major axis, degrees from north through east.
    pub pa: Option<f32>,
    pub vmag: Option<f32>,
    pub bmag: Option<f32>,
    /// Mean surface brightness, magnitudes per square arcsecond.
    pub surface: Option<f32>,
    /// Hubble type of a galaxy ("Sb"); empty for other objects.
    pub hubble: String,
    /// IAU abbreviation of the constellation it is in.
    pub constellation: String,
    pub messier: Option<u16>,
    /// Common names: "Andromeda Galaxy".
    pub names: Vec<String>,
    /// Other designations it is known by, for search.
    pub aliases: Vec<String>,
}

/// Lower case without spaces or hyphens, leading zeros dropped from
/// numbers, and "messier" shortened to "m": "M 031", "M31" and
/// "Messier 31" all fold to "m31".
fn fold(text: &str) -> String {
    let lower: String =
        text.trim().chars().flat_map(char::to_lowercase).filter(|c| !c.is_whitespace() && *c != '-').collect();
    let lower = lower.strip_prefix("messier").map(|rest| format!("m{rest}")).unwrap_or(lower);
    let chars: Vec<char> = lower.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let run: String = chars[start..i].iter().collect();
            let trimmed = run.trim_start_matches('0');
            out.push_str(if trimmed.is_empty() { "0" } else { trimmed });
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

impl DeepSky {
    /// Its magnitude: visual if known, else blue.
    pub fn magnitude(&self) -> Option<f32> {
        self.vmag.or(self.bmag)
    }

    /// Typical colour of a galaxy, blue minus visual magnitude.
    pub const GALAXY_B_MINUS_V: f32 = 0.8;

    /// Its visual magnitude, or an estimate of it from the blue one
    /// (galaxies are about 0.8 brighter in visual light), for deciding when
    /// it is drawn and what it takes to see it. 15 when nothing is known.
    /// No galaxy or nebula is fainter in V than in B: where the catalogue
    /// says so (NGC 253's V is 11.1, its B 7.9), the V is not the whole
    /// object's, and the estimate from B is used.
    pub fn visual(&self) -> f32 {
        let from_blue = |b: f32| if self.kind.symbol() == Symbol::Galaxy { b - Self::GALAXY_B_MINUS_V } else { b };
        match (self.vmag, self.bmag) {
            (Some(v), Some(b)) if v > b => from_blue(b),
            (Some(v), _) => v,
            (None, Some(b)) => from_blue(b),
            (None, None) => 15.0,
        }
    }

    /// The surface brightness of its glow in visual light, magnitudes per
    /// square arcsecond: the catalogue's is blue, and only galaxies have
    /// one.
    pub fn surface_visual(&self) -> Option<f32> {
        let galaxy = self.kind.symbol() == Symbol::Galaxy;
        self.surface.map(|s| if galaxy { s - Self::GALAXY_B_MINUS_V } else { s })
    }

    /// The name it is best known by on a chart: "M31", else its catalogue
    /// designation.
    pub fn short(&self) -> String {
        match self.messier {
            Some(m) => format!("M{m}"),
            None => self.id.clone(),
        }
    }

    /// True if `query` names it: its designation, Messier number, a common
    /// name or an alias, ignoring case, spaces and leading zeros.
    pub fn is_called(&self, query: &str) -> bool {
        let q = fold(query);
        if q.is_empty() {
            return false;
        }
        let messier = self.messier.map(|m| format!("m{m}"));
        std::iter::once(fold(&self.id))
            .chain(messier)
            .chain(self.names.iter().map(|n| fold(n)))
            .chain(self.aliases.iter().map(|n| fold(n)))
            .any(|name| name == q)
    }
}

fn optional(field: &str, what: &str, line: usize) -> Result<Option<f32>, String> {
    if field.is_empty() {
        return Ok(None);
    }
    let x: f32 = field.parse().map_err(|_| format!("line {line}: {what} '{field}' is not a number"))?;
    if !x.is_finite() {
        return Err(format!("line {line}: {what} is not finite"));
    }
    Ok(Some(x))
}

fn list(field: &str) -> Vec<String> {
    field.split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Reads deepsky.tsv. Strict: a file that does not read cleanly is
/// refused whole, so a damaged file never draws half a sky.
pub fn parse_deepsky(text: &str) -> Result<Vec<DeepSky>, String> {
    let mut lines = text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'));
    let header = lines.next().map(|(_, l)| l.split('\t').map(str::trim).collect::<Vec<_>>());
    if header.as_deref() != Some(&COLUMNS[..]) {
        return Err(format!("the header should name the columns {}", COLUMNS.join(", ")));
    }
    let mut objects = Vec::new();
    for (i, line) in lines {
        let n = i + 1;
        if objects.len() >= MAX_OBJECTS {
            return Err(format!("more than {MAX_OBJECTS} objects"));
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [id, kind, ra, dec, major, minor, pa, vmag, bmag, surface, hubble, constellation, messier, names, aliases] =
            cols.as_slice()
        else {
            return Err(format!("line {n}: {} columns, expected {}", cols.len(), COLUMNS.len()));
        };
        let kind = DeepSkyKind::from_code(kind.trim()).ok_or_else(|| format!("line {n}: unknown type '{kind}'"))?;
        let ra = optional(ra, "ra", n)?.ok_or_else(|| format!("line {n}: no ra"))?;
        let dec = optional(dec, "dec", n)?.ok_or_else(|| format!("line {n}: no dec"))?;
        if !(0.0..360.0).contains(&ra) || !(-90.0..=90.0).contains(&dec) {
            return Err(format!("line {n}: position out of range"));
        }
        let axis = |field: &str, what: &str| -> Result<f32, String> {
            let x = optional(field, what, n)?.unwrap_or(0.0);
            if (0.0..2000.0).contains(&x) { Ok(x) } else { Err(format!("line {n}: impossible {what} {x}")) }
        };
        let major = axis(major, "major axis")?;
        let minor = axis(minor, "minor axis")?;
        let magnitude = |field: &str, what: &str| -> Result<Option<f32>, String> {
            match optional(field, what, n)? {
                Some(m) if !(-5.0..30.0).contains(&m) => Err(format!("line {n}: impossible {what} {m}")),
                m => Ok(m),
            }
        };
        let messier = if messier.is_empty() {
            None
        } else {
            match messier.parse::<u16>() {
                Ok(m) if (1..=110).contains(&m) => Some(m),
                _ => return Err(format!("line {n}: Messier number '{messier}' is not 1 to 110")),
            }
        };
        let id = id.trim();
        if id.is_empty() || id.len() > 64 {
            return Err(format!("line {n}: missing or overlong designation"));
        }
        let (a, d) = (f64::from(ra).to_radians(), f64::from(dec).to_radians());
        objects.push(DeepSky {
            id: id.to_string(),
            kind,
            dir: [(d.cos() * a.cos()) as f32, (d.cos() * a.sin()) as f32, d.sin() as f32],
            major,
            minor: if minor > 0.0 { minor } else { major },
            pa: optional(pa, "position angle", n)?,
            vmag: magnitude(vmag, "V magnitude")?,
            bmag: magnitude(bmag, "B magnitude")?,
            surface: magnitude(surface, "surface brightness")?,
            hubble: hubble.trim().to_string(),
            constellation: constellation.trim().to_string(),
            messier,
            names: list(names),
            aliases: list(aliases),
        });
    }
    Ok(objects)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "# comment\nid\ttype\tra\tdec\tmajor\tminor\tpa\tvmag\tbmag\tsurface\thubble\tconstellation\tmessier\tnames\taliases\n";

    #[test]
    fn rows_read_and_names_match() {
        let text = format!(
            "{HEAD}NGC 224\tG\t10.68479\t41.26906\t177.83\t69.66\t35\t3.44\t4.29\t23.63\tSb\tAnd\t31\tAndromeda Galaxy\tUGC 454\n\
             NGC 5457\tG\t210.80242\t54.34875\t23.99\t23.07\t\t7.86\t8.31\t23.70\tSABc\tUMa\t101\t\tM102\n\
             IC 434\tHII\t85.24583\t-2.45833\t\t\t\t\t\t\t\tOri\t\t\t\n"
        );
        let objects = parse_deepsky(&text).unwrap();
        assert_eq!(objects.len(), 3);
        let m31 = &objects[0];
        assert_eq!((m31.kind, m31.messier, m31.short()), (DeepSkyKind::Galaxy, Some(31), "M31".to_string()));
        assert!((m31.dir[2] - (41.26906f32).to_radians().sin()).abs() < 1e-6);
        for q in ["M31", "m 31", "Messier 31", "M031", "NGC 224", "ngc0224", "NGC224", "andromeda galaxy", "UGC454"] {
            assert!(m31.is_called(q), "{q}");
        }
        for q in ["M3", "NGC 22", "Andromeda", ""] {
            assert!(!m31.is_called(q), "{q}");
        }
        assert!(objects[1].is_called("M102"), "an alias");
        assert_eq!(m31.visual(), 3.44, "visual when measured");
        let blue_only = DeepSky { vmag: None, ..m31.clone() };
        assert!((blue_only.visual() - (4.29 - 0.8)).abs() < 1e-6, "a galaxy's blue magnitude, made visual");
        let ngc253 = DeepSky { vmag: Some(11.11), bmag: Some(7.94), ..m31.clone() };
        assert!((ngc253.visual() - (7.94 - 0.8)).abs() < 1e-6, "a V fainter than B is not the whole galaxy's");
        let ic434 = &objects[2];
        assert_eq!((ic434.major, ic434.minor, ic434.magnitude()), (0.0, 0.0, None));
        assert_eq!(ic434.visual(), 15.0, "nothing known");
        assert_eq!(ic434.short(), "IC 434");
        assert_eq!(ic434.kind.symbol(), Symbol::Nebula);
        assert_eq!(ic434.kind.words(), "glowing gas cloud (H II region)");
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = "NGC 1\tG\t1.0\t2.0\t1\t1\t\t12\t\t\t\tPeg\t\t\t";
        assert!(parse_deepsky(&format!("{HEAD}{good}\n")).is_ok());
        for bad in [
            good.replace("\tG\t", "\tGalaxy\t"),
            good.replace("\t1.0\t2.0\t", "\t361\t2.0\t"),
            good.replace("\t1.0\t2.0\t", "\t1.0\t95\t"),
            good.replace("\t1.0\t2.0\t", "\tNaN\t2.0\t"),
            good.replace("\t12\t", "\t99\t"),
            good.replace("\tPeg\t\t", "\tPeg\t111\t"),
            good.replace("\t1\t1\t", "\t-3\t1\t"),
            good.replace("NGC 1\t", "\t"),
            good.trim_end_matches('\t').to_string(),
        ] {
            assert!(parse_deepsky(&format!("{HEAD}{bad}\n")).is_err(), "{bad}");
        }
        assert!(parse_deepsky("id\ttype\n").is_err(), "wrong header");
        assert!(parse_deepsky("").is_err());
    }

    #[test]
    fn folding_ignores_spacing_and_zeros() {
        assert_eq!(fold(" NGC 0224 "), "ngc224");
        assert_eq!(fold("Messier 31"), "m31");
        assert_eq!(fold("ESO 056-115"), "eso56115");
        assert_eq!(fold("IC 10"), "ic10");
        assert_eq!(fold("M100"), "m100");
    }
}
