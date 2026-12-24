// SPDX-License-Identifier: Apache-2.0
//! Reads measure cells. Values are printed with a display format, so a signed value can appear as
//! `-3.2`, `3.2 L`, `R 3.2`, `1.4° O-I` or `(3.2)`.

/// Parses one cell. `decimal_comma` is set for files saved with `;` as the separator.
pub fn parse_measure(cell: &str, decimal_comma: bool) -> Option<f64> {
    let text = cell.trim().trim_start_matches('\'').trim();
    if text.is_empty() {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    let first = chars.iter().position(char::is_ascii_digit)?;
    let mut end = first;
    let mut digits = String::new();
    while end < chars.len() {
        let c = chars[end];
        let next_is_digit = chars.get(end + 1).is_some_and(char::is_ascii_digit);
        match c {
            '0'..='9' => digits.push(c),
            '.' | ',' if next_is_digit => {
                let run = chars[end + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                let usual = if decimal_comma { ',' } else { '.' };
                // The other mark only separates thousands when exactly three digits follow.
                if c == usual || run != 3 {
                    digits.push('.');
                }
            }
            _ => break,
        }
        end += 1;
    }
    let mut start = first;
    // A format such as ".0" can drop the leading zero.
    if start > 0 && chars[start - 1] == '.' {
        digits.insert(0, '.');
        start -= 1;
    }
    let magnitude: f64 = digits.parse().ok()?;
    let before: String = chars[..start].iter().collect();
    let after: String = chars[end..].iter().collect();
    let minus = before.trim_end().ends_with(['-', '\u{2212}'])
        || (before.contains('(') && after.contains(')') && !before.contains(char::is_alphabetic));
    let sign = if minus { -1.0 } else { direction(&before).or_else(|| direction(&after)).unwrap_or(1.0) };
    let value = magnitude * sign;
    value.is_finite().then_some(value)
}

fn direction(text: &str) -> Option<f64> {
    let word: String = text.chars().filter(|c| c.is_alphabetic() || *c == '-').flat_map(char::to_uppercase).collect();
    match word.trim_matches('-') {
        "R" | "RIGHT" | "I-O" | "IN-OUT" | "IN-TO-OUT" | "IO" | "O" | "OPEN" | "U" | "UP" => Some(1.0),
        "L" | "LEFT" | "O-I" | "OUT-IN" | "OUT-TO-IN" | "OI" | "C" | "CLOSED" | "D" | "DN" | "DOWN" => Some(-1.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::parse_measure;

    #[test]
    fn reads_every_signed_form() {
        for (cell, want) in [
            ("151.3", 151.3),
            ("-4.2", -4.2),
            ("\u{2212}4.2", -4.2),
            ("4.2 L", -4.2),
            ("4.2L", -4.2),
            ("4.2 R", 4.2),
            ("L 4.2", -4.2),
            ("R4.2", 4.2),
            ("1.4° O-I", -1.4),
            ("1.4 I-O", 1.4),
            ("2.0 closed", -2.0),
            ("2.0° Open", 2.0),
            ("(3.5)", -3.5),
            ("'-3.5 L", -3.5),
            ("3.0 Down", -3.0),
            ("2,543", 2543.0),
            ("2543 rpm", 2543.0),
            ("0", 0.0),
            (".5", 0.5),
        ] {
            assert_eq!(parse_measure(cell, false), Some(want), "{cell}");
        }
        assert_eq!(parse_measure("4,2 L", true), Some(-4.2));
        assert_eq!(parse_measure("2.543", true), Some(2543.0));
        assert_eq!(parse_measure("151.3", true), Some(151.3));
        assert_eq!(parse_measure("", false), None);
        assert_eq!(parse_measure("n/a", false), None);
    }
}
