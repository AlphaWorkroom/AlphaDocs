//! Conservative offline spelling decisions, never a statistical probability.
use crate::proofing::English;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: English,
    pub enabled: bool,
    pub minimum_score: u8,
    pub learn: bool,
    pub learned: Vec<Learned>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: English::default(),
            enabled: true,
            minimum_score: 95,
            learn: true,
            learned: vec![],
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Learned {
    #[serde(default)]
    pub language: English,
    pub from: String,
    pub to: String,
    pub confirmations: u8,
    pub blocked: bool,
}
impl Settings {
    pub fn normalize(&mut self) {
        self.minimum_score = self.minimum_score.clamp(90, 100);
        self.learned
            .retain(|entry| word(&entry.from) && (entry.blocked || word(&entry.to)));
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
        if let Some(entry) = self
            .learned
            .iter_mut()
            .find(|entry| entry.language == self.language && entry.from == from)
        {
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
                language: self.language,
                from,
                to,
                confirmations: 1,
                blocked: rejected,
            });
        }
    }
}
fn word(text: &str) -> bool {
    text.eq_ignore_ascii_case("i")
        || (3..=32).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_alphabetic())
}
pub fn candidate(original: &str, settings: &Settings, personal: &[String]) -> Option<(String, u8)> {
    candidate_with_suggestions(original, settings, personal, |word| {
        settings.language.all_suggestions(word).ok()
    })
}

pub(crate) fn candidate_with_suggestions(
    original: &str,
    settings: &Settings,
    personal: &[String],
    suggestions: impl FnOnce(&str) -> Option<Vec<String>>,
) -> Option<(String, u8)> {
    if let Some(result) = quick_candidate(original, settings, personal) {
        return result;
    }
    let lower = original.to_ascii_lowercase();
    if settings.language.correctly_spelled(original) {
        return None;
    }
    if let Some(entry) = settings.learned.iter().find(|e| {
        e.language == settings.language && e.from == lower && e.confirmations >= 2 && word(&e.to)
    }) {
        return scored(original, entry.to.clone(), 99, settings);
    }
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
    scored(original, first, 95, settings)
}

// Some(None) is a final decision to leave the word alone. None needs the
// dictionary worker. Common fixes must finish before the next input event.
pub(crate) fn quick_candidate(
    original: &str,
    settings: &Settings,
    personal: &[String],
) -> Option<Option<(String, u8)>> {
    if !settings.enabled
        || !word(original)
        || original == "I"
        || original.chars().skip(1).any(char::is_uppercase)
        || personal.iter().any(|w| w.eq_ignore_ascii_case(original))
    {
        return Some(None);
    }
    let lower = original.to_ascii_lowercase();
    if let Some(entry) = settings
        .learned
        .iter()
        .find(|e| e.language == settings.language && e.from == lower)
    {
        if entry.blocked {
            return Some(None);
        }
        if entry.confirmations >= 2 && original != "i" {
            return None;
        }
    }
    if original == "i" {
        return Some(Some(("I".into(), 100)));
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
        "somthing" => Some("something"),
        "taht" => Some("that"),
        "woudl" => Some("would"),
        "couldnt" => Some("couldn't"),
        "didnt" => Some("didn't"),
        "wouldnt" => Some("wouldn't"),
        "shouldnt" => Some("shouldn't"),
        _ => None,
    };
    known
        .or_else(|| regional_spelling(&lower, settings.language))
        .map(|text| scored(original, text.into(), 98, settings))
}

fn regional_spelling(word: &str, language: English) -> Option<&'static str> {
    const PAIRS: &[(&str, &str)] = &[
        ("colour", "color"),
        ("colours", "colors"),
        ("coloured", "colored"),
        ("favourite", "favorite"),
        ("favourites", "favorites"),
        ("centre", "center"),
        ("theatre", "theater"),
        ("behaviour", "behavior"),
        ("honour", "honor"),
        ("neighbour", "neighbor"),
        ("flavour", "flavor"),
        ("labour", "labor"),
        ("organise", "organize"),
        ("organisation", "organization"),
        ("realise", "realize"),
        ("recognise", "recognize"),
        ("travelling", "traveling"),
        ("optimise", "optimize"),
        ("apologise", "apologize"),
        ("aluminium", "aluminum"),
        ("catalogue", "catalog"),
    ];
    PAIRS.iter().find_map(|&(uk, us)| {
        let (from, to) = if language == English::American {
            (uk, us)
        } else {
            (us, uk)
        };
        (word == from).then_some(to)
    })
}

fn scored(
    original: &str,
    replacement: String,
    score: u8,
    settings: &Settings,
) -> Option<(String, u8)> {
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
    fn dictionaries_correct_by_region_and_remember_undo_per_language() {
        let mut settings = Settings::default();
        for (language, local, other) in [
            (English::Australian, "colour", "color"),
            (English::British, "colour", "color"),
            (English::American, "color", "colour"),
        ] {
            settings.language = language;
            assert!(candidate(local, &settings, &[]).is_none());
            assert_eq!(candidate(other, &settings, &[]).unwrap().0, local);
            assert_eq!(
                quick_candidate(other, &settings, &[]).unwrap().unwrap().0,
                local
            );
            let mut doc = crate::model::Document::new("Language check");
            doc.blocks = vec![crate::model::Block::Paragraph(
                crate::model::Paragraph::from_text("colour color"),
            )];
            let issues = language.check(&doc, &[]).unwrap();
            assert_eq!(issues.len(), 1);
            assert_eq!(issues[0].original, other);
            assert!(issues[0].suggestions.iter().any(|s| s == local));
            assert_eq!(candidate("i", &settings, &[]), Some(("I".into(), 100)));
            settings.remember("i", "I", true);
            assert!(candidate("i", &settings, &[]).is_none());
        }
        assert!(English::British.correctly_spelled("programme"));
        assert!(!English::Australian.correctly_spelled("programme"));
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.language, English::American);
        assert!(candidate("i", &restored, &[]).is_none());
    }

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
