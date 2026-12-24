// SPDX-License-Identifier: Apache-2.0
pub mod charts;
pub mod icons;
pub mod medal;
pub mod parts;
pub mod rings;

pub const CSS: &str = include_str!("../../assets/app.css");

pub fn scroll_to_top() {
    dioxus::prelude::document::eval("requestAnimationFrame(() => document.querySelector('.page')?.scrollTo(0, 0));");
}

/// WCAG contrast of the colour tokens, checked in both themes.
#[cfg(test)]
mod tests {
    use super::CSS;
    use std::collections::HashMap;

    fn block(selector: &str) -> HashMap<&str, &str> {
        let start = CSS.find(selector).unwrap() + selector.len();
        let body = &CSS[start..start + CSS[start..].find('}').unwrap()];
        body.split(';')
            .filter_map(|line| line.trim().strip_prefix("--")?.split_once(':'))
            .map(|(k, v)| (k.trim(), v.trim()))
            .collect()
    }

    fn luminance(hex: &str) -> f64 {
        let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap();
        let part = |shift: u32| {
            let c = f64::from((n >> shift) & 255) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn colours_meet_wcag_aa_in_both_themes() {
        for selector in [":root {", ":root[data-theme=\"dark\"] {"] {
            let t = block(selector);
            for back in ["bg", "surface"] {
                for text in ["ink", "ink-2", "swings", "strikes", "minutes", "bad"] {
                    let c = contrast(t[text], t[back]);
                    assert!(c >= 4.5, "{selector} {text} on {back}: {c:.2}");
                }
            }
            for name in ["swings", "strikes", "minutes", "bad"] {
                let c = contrast(t[name], t[format!("{name}-soft").as_str()]);
                assert!(c >= 4.5, "{selector} {name} on its soft tint: {c:.2}");
            }
            for name in ["swings-mark", "strikes-mark", "minutes-mark"] {
                for back in ["bg", "surface"] {
                    let c = contrast(t[name], t[back]);
                    assert!(c >= 3.0, "{selector} {name} on {back}: {c:.2}");
                }
            }
            assert!(contrast(t["on-accent"], t["accent"]) >= 4.5);
            assert!(contrast(t["ink-2"], t["fill"]) >= 4.5, "{selector} ink-2 on fill");
        }
    }

    #[test]
    fn the_system_dark_theme_matches_the_chosen_one() {
        let system = &CSS[CSS.find("@media (prefers-color-scheme: dark)").unwrap()..];
        let start = system.find(":root:not([data-theme=\"light\"]) {").unwrap();
        let inner = &system[start..start + system[start..].find('}').unwrap()];
        let chosen = block(":root[data-theme=\"dark\"] {");
        for (name, value) in &chosen {
            assert!(inner.contains(&format!("--{name}: {value};")), "{name}");
        }
    }
}
