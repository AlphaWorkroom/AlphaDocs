//! Conservative offline spelling decisions, never a statistical probability.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub minimum_score: u8,
    pub learn: bool,
    pub learned: Vec<Learned>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            minimum_score: 95,
            learn: true,
            learned: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Learned {
    pub from: String,
    pub to: String,
    pub confirmations: u8,
    pub blocked: bool,
}
impl Settings {
    pub fn normalize(&mut self) {
        self.minimum_score = self.minimum_score.clamp(90, 100);
        self.learned
            .retain(|entry| word(&entry.from) && word(&entry.to));
        if self.learned.len() > 512 {
            self.learned.drain(..self.learned.len() - 512);
        }
    }
    pub fn remember(&mut self, from: &str, to: &str, rejected: bool) {
        if !self.learn || !word(from) || (!rejected && !word(to)) {
            return;
        }
        let from = from.to_ascii_lowercase();
        let to = to.to_ascii_lowercase();
        if let Some(entry) = self.learned.iter_mut().find(|entry| entry.from == from) {
            if rejected {
                entry.blocked = true;
            } else if entry.to == to {
                entry.confirmations = entry.confirmations.saturating_add(1);
                entry.blocked = false;
            } else {
                entry.to = to;
                entry.confirmations = 1;
                entry.blocked = false;
            }
        } else {
            if self.learned.len() >= 512 {
                self.learned.remove(0);
            }
            self.learned.push(Learned {
                from,
                to,
                confirmations: 1,
                blocked: rejected,
            });
        }
    }
}
fn word(text: &str) -> bool {
    (3..=32).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_alphabetic())
}
pub fn candidate(original: &str, settings: &Settings, personal: &[String]) -> Option<(String, u8)> {
    candidate_with_suggestions(original, settings, personal, |word| {
        crate::proofing::all_suggestions(word).ok()
    })
}

pub(crate) fn candidate_with_suggestions(
    original: &str,
    settings: &Settings,
    personal: &[String],
    suggestions: impl FnOnce(&str) -> Option<Vec<String>>,
) -> Option<(String, u8)> {
    if !settings.enabled
        || !word(original)
        || personal.iter().any(|w| w.eq_ignore_ascii_case(original))
    {
        return None;
    }
    let lower = original.to_ascii_lowercase();
    let learned = settings.learned.iter().find(|entry| entry.from == lower);
    if learned.is_some_and(|entry| entry.blocked) {
        return None;
    }
    // Never change an already valid dictionary word or an acronym/mixed-case name.
    if crate::proofing::correctly_spelled(original)
        || original.chars().skip(1).any(char::is_uppercase)
    {
        return None;
    }
    let known = match lower.as_str() {
        "teh" => Some("the"),
        "adn" => Some("and"),
        "hte" => Some("the"),
        "recieve" => Some("receive"),
        "recieved" => Some("received"),
        "seperate" => Some("separate"),
        "seperately" => Some("separately"),
        "definately" => Some("definitely"),
        "definatly" => Some("definitely"),
        "occured" => Some("occurred"),
        "occurrance" => Some("occurrence"),
        "untill" => Some("until"),
        "becuase" => Some("because"),
        "beacuse" => Some("because"),
        "thier" => Some("their"),
        "wierd" => Some("weird"),
        "adress" => Some("address"),
        "acheive" => Some("achieve"),
        "acheived" => Some("achieved"),
        "enviroment" => Some("environment"),
        "goverment" => Some("government"),
        "neccessary" => Some("necessary"),
        "necesary" => Some("necessary"),
        "succesful" => Some("successful"),
        "sucessful" => Some("successful"),
        "accomodate" => Some("accommodate"),
        "tommorow" => Some("tomorrow"),
        "tomorow" => Some("tomorrow"),
        "langauge" => Some("language"),
        "begining" => Some("beginning"),
        "writting" => Some("writing"),
        _ => None,
    };
    let (replacement, score) =
        if let Some(entry) = learned.filter(|e| e.confirmations >= 2 && word(&e.to)) {
            (entry.to.clone(), 99)
        } else if let Some(known) = known {
            (known.to_owned(), 98)
        } else {
            // A unique one-edit candidate; ambiguous, short and proper-name cases stay manual.
            if lower.len() < 5 || original != lower {
                return None;
            }
            let candidates = suggestions(&lower)?;
            if candidates.len() > 128 {
                return None;
            }
            let mut nearby = candidates
                .into_iter()
                .filter(|s| word(s) && one_edit(&lower, s));
            let first = nearby.next()?;
            if nearby.any(|next| !next.eq_ignore_ascii_case(&first)) {
                return None;
            }
            (first, 95)
        };
    if score < settings.minimum_score.clamp(90, 100) {
        return None;
    }
    let mut replacement = replacement;
    if original.starts_with(char::is_uppercase) {
        replacement[..1].make_ascii_uppercase();
    }
    Some((replacement, score))
}
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let common = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    match a.len().cmp(&b.len()) {
        std::cmp::Ordering::Equal => {
            common < a.len()
                && (a[common + 1..] == b[common + 1..]
                    || (common + 1 < a.len()
                        && a[common] == b[common + 1]
                        && a[common + 1] == b[common]
                        && a[common + 2..] == b[common + 2..]))
        }
        std::cmp::Ordering::Less => b.len() == a.len() + 1 && a[common..] == b[common + 1..],
        std::cmp::Ordering::Greater => a.len() == b.len() + 1 && a[common + 1..] == b[common..],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conservative_defaults_and_learning_respect_rejections() {
        let mut settings = Settings::default();
        assert_eq!(candidate("Teh", &settings, &[]), Some(("The".into(), 98)));
        for text in [
            "their",
            "May",
            "ACME",
            "McDonald",
            "café",
            "http://teh.com",
            "pre-launch",
        ] {
            assert!(candidate(text, &settings, &[]).is_none(), "{text}");
        }
        assert!(candidate("teh", &settings, &["teh".into()]).is_none());
        settings.minimum_score = 99;
        assert!(candidate("teh", &settings, &[]).is_none());
        settings.remember("teh", "the", false);
        settings.remember("teh", "the", false);
        assert_eq!(candidate("teh", &settings, &[]), Some(("the".into(), 99)));
        settings.remember("teh", "the", true);
        assert!(candidate("teh", &settings, &[]).is_none());
        let decoded: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(candidate("teh", &decoded, &[]).is_none());
    }
}
