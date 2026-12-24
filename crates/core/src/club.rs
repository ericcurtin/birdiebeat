// SPDX-License-Identifier: Apache-2.0
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClubKind {
    Driver,
    Wood(u8),
    Hybrid(u8),
    Iron(u8),
    Wedge,
    Putter,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Club {
    pub name: String,
    pub kind: ClubKind,
}

impl Club {
    /// Recognises short codes ("DR", "I7", "7i") and long names. Anything else keeps its own name,
    /// because players can rename clubs.
    pub fn parse(raw: &str) -> Club {
        let trimmed = raw.trim();
        let up = trimmed.to_uppercase();
        let digits: String = up.chars().filter(char::is_ascii_digit).collect();
        let letters: String = up.chars().filter(|c| c.is_alphabetic()).collect();
        let number: Option<u8> = digits.parse().ok();
        let known = |name: String, kind| Club { name, kind };

        match (letters.as_str(), number) {
            ("D" | "DR" | "DRIVER" | "DRV", None) | ("W" | "WOOD", Some(1)) => known("Driver".into(), ClubKind::Driver),
            ("W" | "FW" | "WOOD" | "FAIRWAYWOOD" | "FAIRWAY", Some(n @ 2..=15)) => {
                known(format!("{n} Wood"), ClubKind::Wood(n))
            }
            ("H" | "HY" | "HYB" | "HYBRID" | "RESCUE", Some(n @ 1..=9)) => {
                known(format!("{n} Hybrid"), ClubKind::Hybrid(n))
            }
            ("I" | "IR" | "IRON", Some(n @ 1..=9)) => known(format!("{n} Iron"), ClubKind::Iron(n)),
            ("PW" | "PITCHINGWEDGE", None) => known("Pitching Wedge".into(), ClubKind::Wedge),
            ("GW" | "GAPWEDGE", None) => known("Gap Wedge".into(), ClubKind::Wedge),
            ("AW" | "APPROACHWEDGE", None) => known("Approach Wedge".into(), ClubKind::Wedge),
            ("SW" | "SANDWEDGE", None) => known("Sand Wedge".into(), ClubKind::Wedge),
            ("LW" | "LOBWEDGE", None) => known("Lob Wedge".into(), ClubKind::Wedge),
            ("" | "DEG" | "DEGREE" | "WEDGE" | "DEGWEDGE" | "W", Some(n @ 44..=66)) => {
                known(format!("{n}° Wedge"), ClubKind::Wedge)
            }
            ("PT" | "P" | "PUTTER", None) => known("Putter".into(), ClubKind::Putter),
            _ => {
                let kind = if letters.contains("PUTT") {
                    ClubKind::Putter
                } else if letters.contains("WEDGE") {
                    ClubKind::Wedge
                } else if letters.contains("DRIVER") {
                    ClubKind::Driver
                } else {
                    match (letters.contains("IRON"), letters.contains("HYB"), letters.contains("WOOD"), number) {
                        (true, _, _, Some(n @ 1..=9)) => ClubKind::Iron(n),
                        (_, true, _, Some(n @ 1..=9)) => ClubKind::Hybrid(n),
                        (_, _, true, Some(n @ 2..=15)) => ClubKind::Wood(n),
                        _ => ClubKind::Unknown,
                    }
                };
                let name = if trimmed.is_empty() { "Unknown club" } else { trimmed };
                known(name.to_string(), kind)
            }
        }
    }

    /// Longest club first.
    pub fn order(&self) -> (u8, u8, &str) {
        let (group, n) = match self.kind {
            ClubKind::Driver => (0, 0),
            ClubKind::Wood(n) => (1, n),
            ClubKind::Hybrid(n) => (2, n),
            ClubKind::Iron(n) => (3, n),
            ClubKind::Wedge => (4, wedge_rank(&self.name)),
            ClubKind::Unknown => (5, 0),
            ClubKind::Putter => (6, 0),
        };
        (group, n, &self.name)
    }

    pub fn short(&self) -> String {
        match self.kind {
            ClubKind::Driver => "DR".into(),
            ClubKind::Wood(n) => format!("{n}W"),
            ClubKind::Hybrid(n) => format!("{n}H"),
            ClubKind::Iron(n) => format!("{n}i"),
            _ => match self.name.as_str() {
                "Pitching Wedge" => "PW".into(),
                "Gap Wedge" => "GW".into(),
                "Approach Wedge" => "AW".into(),
                "Sand Wedge" => "SW".into(),
                "Lob Wedge" => "LW".into(),
                "Putter" => "PT".into(),
                other => {
                    let digits: String = other.chars().filter(char::is_ascii_digit).take(2).collect();
                    if digits.is_empty() {
                        other.chars().take(2).collect::<String>().to_uppercase()
                    } else {
                        format!("{digits}°")
                    }
                }
            },
        }
    }

    /// Smash factor (ball speed divided by club speed) that counts as a clean strike.
    /// It falls with loft, because a lofted face passes on less speed.
    pub fn clean_smash(&self) -> Option<f64> {
        Some(match self.kind {
            ClubKind::Driver => 1.42,
            ClubKind::Wood(_) => 1.38,
            ClubKind::Hybrid(_) => 1.35,
            ClubKind::Iron(n) => 1.42 - 0.025 * f64::from(n),
            ClubKind::Wedge => 1.17 - 0.0078 * f64::from(wedge_rank(&self.name).saturating_sub(46)),
            ClubKind::Putter | ClubKind::Unknown => return None,
        })
    }
}

fn wedge_rank(name: &str) -> u8 {
    match name {
        "Pitching Wedge" => 46,
        "Gap Wedge" => 50,
        "Approach Wedge" => 51,
        "Sand Wedge" => 56,
        "Lob Wedge" => 60,
        other => other.chars().filter(char::is_ascii_digit).take(2).collect::<String>().parse().unwrap_or(62),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_codes_and_names() {
        for (raw, name) in [
            ("DR", "Driver"),
            ("W3", "3 Wood"),
            ("5W", "5 Wood"),
            ("H4", "4 Hybrid"),
            ("I7", "7 Iron"),
            ("7 iron", "7 Iron"),
            ("PW", "Pitching Wedge"),
            ("LW", "Lob Wedge"),
            ("56°", "56° Wedge"),
            ("Putter", "Putter"),
            ("Old Faithful", "Old Faithful"),
        ] {
            assert_eq!(Club::parse(raw).name, name, "{raw}");
        }
        assert_eq!(Club::parse("My 7 Iron!").kind, ClubKind::Iron(7));
    }

    #[test]
    fn orders_the_bag() {
        let mut bag: Vec<Club> =
            ["LW", "PT", "I9", "DR", "PW", "W3", "I4", "H4"].iter().map(|c| Club::parse(c)).collect();
        bag.sort_by(|a, b| a.order().cmp(&b.order()));
        let short: Vec<String> = bag.iter().map(Club::short).collect();
        assert_eq!(short, ["DR", "3W", "4H", "4i", "9i", "PW", "LW", "PT"]);
    }
}
