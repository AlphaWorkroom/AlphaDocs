//! Compact styled runs on disk, scalar-addressed copy-on-write text in memory.
//! Older native files stored one full style per character; both encodings load.
use super::{SharedVec, StyledChar};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
struct Run {
    text: String,
    style: super::SharedTextStyle,
}
#[derive(Serialize, Deserialize)]
struct Runs {
    runs: Vec<Run>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredText {
    Compact(Runs),
    Legacy(Vec<StyledChar>),
}

pub fn serialize<S: Serializer>(
    chars: &SharedVec<StyledChar>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut runs: Vec<Run> = vec![];
    for ch in chars {
        if let Some(last) = runs.last_mut()
            && last.style == ch.style
        {
            last.text.push(ch.ch);
        } else {
            runs.push(Run {
                text: ch.ch.to_string(),
                style: ch.style.clone(),
            });
        }
    }
    Runs { runs }.serialize(serializer)
}
pub fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<SharedVec<StyledChar>, D::Error> {
    Ok(match StoredText::deserialize(deserializer)? {
        StoredText::Legacy(mut chars) => {
            let mut previous: Option<super::SharedTextStyle> = None;
            for ch in &mut chars {
                if let Some(style) = &previous
                    && *style == ch.style
                {
                    ch.style = style.clone();
                } else {
                    previous = Some(ch.style.clone());
                }
            }
            chars.into()
        }
        StoredText::Compact(data) => data
            .runs
            .into_iter()
            .flat_map(|run| {
                run.text
                    .chars()
                    .map(|ch| StyledChar {
                        ch,
                        style: run.style.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .collect(),
    })
}
#[cfg(test)]
mod tests {
    use crate::model::{Baseline, Paragraph};
    #[test]
    fn compact_runs_preserve_unicode_and_mixed_styles() {
        let mut p = Paragraph::from_text("Café e\u{301} 👩‍🔬 H2O");
        p.chars.last_mut().unwrap().style.baseline = Baseline::Subscript;
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"runs\""));
        assert_eq!(json.matches("\"text\"").count(), 2);
        assert_eq!(serde_json::from_str::<Paragraph>(&json).unwrap(), p);
    }
    #[test]
    fn character_styles_share_storage_and_detach_without_changing_snapshots() {
        let mut p = Paragraph::from_text("Shared café 👩‍🔬 formatting");
        assert!(std::mem::size_of::<super::StyledChar>() <= 16);
        assert!(p.chars[0].style.shares_storage(&p.chars[1].style));
        let original = p.clone();
        p.chars[0].style.bold = true;
        assert!(!p.chars[1].style.bold && !original.chars[0].style.bold);
        p.set_heading(2);
        assert!(p.chars[0].style.shares_storage(&p.chars[1].style));
        assert_eq!(
            serde_json::from_str::<Paragraph>(&serde_json::to_string(&p).unwrap()).unwrap(),
            p
        );
        let legacy = format!(
            "{{\"chars\":{}}}",
            serde_json::to_string(&original.chars).unwrap()
        );
        let loaded: Paragraph = serde_json::from_str(&legacy).unwrap();
        assert_eq!(loaded.chars, original.chars);
        assert!(loaded.chars[0].style.shares_storage(&loaded.chars[1].style));
    }
}
