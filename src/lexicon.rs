use crate::persistence;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
    sync::OnceLock,
};
pub const NOTICE: &str = include_str!("../assets/proofing/lexicon-notices.txt");
pub fn path() -> std::path::PathBuf {
    persistence::data_dir().join("dictionary/webster.txt")
}
const HASH: &str = "86fb9c28c32008ea288ca4bcf34f4f0d3d11ccf9e0898294d98b73671497f1d3";
fn verify(data: &[u8]) -> Result<(), String> {
    if format!("{:x}", Sha256::digest(data)) != HASH {
        return Err("Webster’s edition has changed or the download was incomplete. The standard dictionary is still available.".into());
    }
    Ok(())
}
pub fn download() -> Result<(), String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(240)))
        .build()
        .into();
    let data = agent
        .get("https://www.gutenberg.org/cache/epub/29765/pg29765.txt")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .with_config()
        .limit(32_000_000)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    verify(&data)?;
    persistence::atomic_write(&path(), &data)
}
struct Books {
    senses: String,
    sounds: String,
}
fn books() -> Result<&'static Books, String> {
    static BOOKS: OnceLock<Result<Books, String>> = OnceLock::new();
    BOOKS
        .get_or_init(|| {
            let mut z = zip::ZipArchive::new(Cursor::new(
                include_bytes!("../assets/proofing/english.zip").as_slice(),
            ))
            .map_err(|e| e.to_string())?;
            let mut read = |name: &str| -> Result<String, String> {
                let mut s = String::new();
                z.by_name(name)
                    .map_err(|e| e.to_string())?
                    .read_to_string(&mut s)
                    .map_err(|e| e.to_string())?;
                Ok(s)
            };
            Ok(Books {
                senses: read("senses")?,
                sounds: read("sounds")?,
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}
#[derive(Default, Debug)]
pub struct Results {
    pub meanings: Vec<String>,
    pub synonyms: Vec<String>,
    pub opposites: Vec<String>,
    pub related: Vec<String>,
    pub sound: String,
    pub history: String,
}
pub const MODES: [&str; 6] = [
    "Dictionary",
    "Reverse dictionary",
    "Letter pattern",
    "Anagrams",
    "Rhymes",
    "Sounds like",
];
pub const POS: [&str; 5] = ["Any word class", "noun", "verb", "adj", "adv"];
#[derive(Clone, Default)]
pub struct Query {
    pub text: String,
    pub mode: usize,
    pub pos: usize,
    pub length: usize,
    pub common: bool,
}
fn pattern(p: &[u8], s: &[u8]) -> bool {
    let (mut i, mut j, mut star, mut back) = (0, 0, None, 0);
    while j < s.len() {
        let c = s[j].to_ascii_lowercase();
        let vowel = b"aeiou".contains(&c);
        match p.get(i) {
            Some(b'*') => {
                i += 1;
                star = Some(i);
                back = j;
            }
            Some(&x)
                if x == c
                    || x == b'?'
                    || (x == b'@' && vowel)
                    || (x == b'#' && !vowel && c.is_ascii_alphabetic()) =>
            {
                i += 1;
                j += 1;
            }
            _ => {
                if let Some(k) = star {
                    back += 1;
                    j = back;
                    i = k
                } else {
                    return false;
                }
            }
        }
    }
    p[i..].iter().all(|&b| b == b'*')
}
fn rhyme(s: &str) -> &str {
    let mut tail = "";
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() {
            let start = s[..i].rfind(' ').map_or(0, |n| n + 1);
            if c != '0' || tail.is_empty() {
                tail = &s[start..]
            }
        }
    }
    tail
}
fn sorted(s: &str) -> Vec<u8> {
    let mut a: Vec<_> = s
        .bytes()
        .filter(u8::is_ascii_alphabetic)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    a.sort_unstable();
    a
}
fn historic(q: &str, text: &str) -> Option<String> {
    let (_, body) = text.split_once("*** START OF")?;
    let mut lines = body.lines().skip(1);
    let heading = |line: &str| {
        line.len() < 100
            && line.chars().any(char::is_alphabetic)
            && line.chars().all(|c| c.is_uppercase() || " -';".contains(c))
    };
    lines.find(|s| heading(s) && s.split(';').any(|w| w.trim().eq_ignore_ascii_case(q)))?;
    Some(
        lines
            .take_while(|s| !heading(s) && !s.starts_with("*** END"))
            .take(70)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}
fn add(out: &mut Vec<String>, words: &str, q: &str) {
    for w in words
        .split('|')
        .filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case(q))
    {
        if out.len() < 60 && !out.iter().any(|x| x == w) {
            out.push(w.into())
        }
    }
}
pub fn search(query: Query) -> Result<Results, String> {
    let q = query.text.trim().to_lowercase();
    if q.is_empty() || q.len() > 160 {
        return Err("Enter a word or short description.".into());
    }
    let b = books()?;
    let mut out = Results::default();
    let mut sound = "";
    let mut freq = HashMap::new();
    for line in b.sounds.lines() {
        let mut it = line.split('\t');
        let (w, f, s) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        if query.common && f != "0" {
            freq.insert(w, f.parse::<usize>().unwrap_or_default());
        }
        if w == q {
            sound = s;
            out.sound = format!(
                "{} · {} syllables\nWordNet tagged uses  {}",
                s,
                s.bytes().filter(u8::is_ascii_digit).count(),
                f
            );
        }
    }
    let mode = query.mode;
    if mode >= 4 && sound.is_empty() {
        return Err("No pronunciation found. Try the base word.".into());
    }
    let allowed = |w: &str| query.length == 0 || w.chars().count() == query.length;
    let mut hits = Vec::new();
    let (mask, meaning) = if mode == 2 {
        q.split_once(':').unwrap_or((&q, ""))
    } else {
        ("*", q.as_str())
    };
    let terms: HashSet<_> = meaning
        .split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "a" | "an" | "the" | "of" | "on" | "in" | "to" | "for" | "and" | "is" | "that"
            )
        })
        .collect();
    let letters = sorted(&q);
    let mut eligible = HashSet::new();
    for row in b.senses.lines() {
        let mut fields = row.split('\t');
        let part = fields.next().unwrap();
        if query.pos != 0 && POS[query.pos] != part {
            continue;
        }
        let words = fields.next().unwrap();
        if mode >= 4 {
            if query.pos != 0 {
                eligible.extend(words.split('|').map(str::to_lowercase));
            }
            continue;
        }
        let gloss = fields.next().unwrap();
        if mode == 0 {
            if words.split('|').any(|w| w.eq_ignore_ascii_case(&q)) {
                out.meanings.push(format!("{part} · {gloss}"));
                add(&mut out.synonyms, words, &q);
                add(&mut out.opposites, fields.next().unwrap(), &q);
                add(&mut out.related, fields.next().unwrap(), &q);
            }
            continue;
        }
        let mut score = 0;
        if mode == 1 || mode == 2 && !meaning.is_empty() {
            let lower = gloss.to_lowercase();
            score = lower
                .split(|c: char| !c.is_alphanumeric())
                .filter(|s| terms.contains(s))
                .collect::<HashSet<_>>()
                .len();
            if score == 0 {
                continue;
            }
            if lower.contains(meaning) {
                score += 2
            }
        }
        for w in words.split('|').filter(|w| allowed(w)) {
            if mode == 2 && !pattern(mask.as_bytes(), w.as_bytes()) {
                continue;
            }
            if mode == 3
                && (w.len() != letters.len() || sorted(w) != letters || w.eq_ignore_ascii_case(&q))
            {
                continue;
            }
            hits.push((score, w));
        }
    }
    if mode >= 4 {
        for row in b.sounds.lines() {
            let mut fields = row.split('\t');
            let word = fields.next().unwrap();
            let s = fields.nth(1).unwrap();
            if s.is_empty()
                || word == q
                || !allowed(word)
                || query.pos != 0 && !eligible.contains(word)
            {
                continue;
            }
            if mode == 4 {
                if rhyme(sound) == rhyme(s) {
                    hits.push((1, word))
                }
            } else if sound == s {
                hits.push((3, word))
            } else if sound.split_whitespace().count() == s.split_whitespace().count()
                && sound
                    .split_whitespace()
                    .zip(s.split_whitespace())
                    .filter(|(a, b)| a != b)
                    .take(2)
                    .count()
                    == 1
            {
                hits.push((1, word))
            }
        }
    }
    hits.sort_unstable_by_key(|&(score, w)| {
        (
            std::cmp::Reverse((score, freq.get(w).copied().unwrap_or_default())),
            w,
        )
    });
    for (_, w) in hits {
        add(&mut out.related, w, &q);
        if out.related.len() == 60 {
            break;
        }
    }
    if mode == 0 && query.pos == 0 && path().is_file() {
        let data = std::fs::read(path()).unwrap_or_default();
        if verify(&data).is_ok() {
            out.history = historic(&q, &String::from_utf8_lossy(&data)).unwrap_or_default();
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_modes() {
        let run = |text: &str, mode| {
            search(Query {
                text: text.into(),
                mode,
                ..Default::default()
            })
            .unwrap()
        };
        let happy = run("happy", 0);
        assert!(
            !happy.meanings.is_empty()
                && !happy.synonyms.is_empty()
                && happy.opposites.contains(&"unhappy".to_string())
        );
        assert!(
            run("smell of rain", 1)
                .related
                .contains(&"petrichor".into())
        );
        assert!(run("p*or:rain", 2).related.contains(&"petrichor".into()));
        assert!(run("listen", 3).related.contains(&"silent".into()));
        assert!(run("orange", 4).sound.contains("syllables"));
        assert!(run("night", 5).related.contains(&"knight".into()));
        assert!(verify(b"incomplete").is_err());
    }
    #[test]
    #[ignore = "Downloads Webster's into a disposable profile"]
    fn optional_pack() {
        assert!(std::env::var_os("ALPHADOCS_DATA_DIR").is_some());
        download().unwrap();
        let result = search(Query {
            text: "happy".into(),
            ..Default::default()
        })
        .unwrap();
        assert!(result.history.contains("Etym:"));
    }
}
