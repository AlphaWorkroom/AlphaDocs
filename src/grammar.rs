//! On-demand English spelling and grammar review. All offsets are Unicode scalar offsets
//! into a specific active-tab snapshot, including paragraphs in table cells.
use crate::{autocorrect, engine::Editor, model::*, proofing};
use harper_core::{
    Dialect, FstDictionary,
    linting::{LintGroup, Linter, Suggestion},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug)]
pub(crate) struct Change {
    pub address: Address,
    pub start: usize,
    pub original: String,
    pub choices: Vec<String>,
    pub message: String,
    pub context: String,
    pub selected: Option<usize>,
}

impl Change {
    fn end(&self) -> usize {
        self.start + self.original.chars().count()
    }
    fn new(
        address: Address,
        start: usize,
        original: String,
        choices: Vec<String>,
        message: String,
    ) -> Self {
        Self {
            address,
            start,
            original,
            selected: (choices.len() == 1).then_some(0),
            choices,
            message,
            context: String::new(),
        }
    }
}

// Rank suggestions once per distinct spelling. The explicit review can offer
// dictionary-backed fixes for compound typos without changing as-you-type rules.
fn spelling(word: &str, settings: &autocorrect::Settings) -> (Vec<String>, Option<usize>) {
    let mut options = settings.language.all_suggestions(word).unwrap_or_default();
    let lower = word.to_ascii_lowercase();
    let blocked = settings
        .learned
        .iter()
        .any(|e| e.language == settings.language && e.from == lower && e.blocked);
    let mut preferred =
        autocorrect::candidate_with_suggestions(word, settings, &[], |_| Some(options.clone()))
            .map(|(text, _)| text);
    if preferred.is_none()
        && !blocked
        && settings.minimum_score <= 95
        && (3..=32).contains(&word.len())
        && word.bytes().all(|c| c.is_ascii_alphabetic())
        && !word.chars().skip(1).any(char::is_uppercase)
    {
        if lower.ends_with("nt") {
            let mut contraction = word.to_owned();
            contraction.insert(word.len() - 1, '\'');
            if settings.language.correctly_spelled(&contraction) {
                preferred = Some(contraction);
            }
        } else if let [only] = options.as_slice()
            && word.len() >= 8
            && word == lower
            && only.bytes().all(|b| b.is_ascii_lowercase())
            && only.len() + 1 == word.len()
            && (0..word.len()).any(|i| {
                let mut shorter = word.to_owned();
                shorter.remove(i);
                let mut bytes = shorter.into_bytes();
                (1..bytes.len()).any(|j| {
                    bytes.swap(j - 1, j);
                    let same = bytes == only.as_bytes();
                    bytes.swap(j - 1, j);
                    same
                })
            })
        {
            preferred = Some(only.clone());
        }
    }
    let selected = if let Some(text) = preferred {
        options.retain(|s| s != &text);
        options.insert(0, text);
        Some(0)
    } else {
        None
    };
    options.truncate(6);
    (options, selected)
}

pub(crate) fn review(
    doc: &Document,
    ignored: &[String],
    settings: &autocorrect::Settings,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<Change>, String> {
    let basic = proofing::markers_cancellable(doc, ignored, settings.language, cancelled)?;
    let mut cache = std::collections::HashMap::new();
    let mut basic = basic
        .into_iter()
        .filter(|i| i.message != "Check the indefinite article")
        .peekable();
    let mut rules = LintGroup::new_curated_empty_config(
        FstDictionary::curated(),
        match settings.language {
            proofing::English::Australian => Dialect::Australian,
            proofing::English::British => Dialect::British,
            proofing::English::American => Dialect::American,
        },
    );
    // Harper handles grammar. Spelling uses the same dictionary as live proofing.
    for rule in [
        "AnA",
        "SentenceCapitalization",
        "CommaFixes",
        "ModalOf",
        "DespiteOf",
        "InflectedVerbAfterTo",
        "ItsContraction",
        "LetsConfusion",
        "PossessiveYour",
        "PronounContraction",
        "ThenThan",
        "Everyday",
        "ElsePossessive",
        "SinceDuration",
        "AdjectiveOfA",
        "MultipleSequentialPronouns",
        "TheMy",
        "CorrectNumberSuffix",
        "FewUnitsOfTimeAgo",
        "AskNoPreposition",
        "ForNoun",
    ] {
        rules.config.set_rule_enabled(rule, true);
    }
    let mut changes = Vec::new();
    for address in doc.addresses() {
        if cancelled() {
            return Err("Review cancelled".into());
        }
        let Some(p) = doc.paragraph(address) else {
            continue;
        };
        let mut candidates = vec![];
        while let Some(issue) = basic.next_if(|i| i.address == address) {
            let mut change = Change::new(
                address,
                issue.start,
                issue.original,
                issue.suggestions,
                issue.message.into(),
            );
            if !issue.grammar {
                if p.formula.is_some() {
                    continue;
                }
                if cancelled() {
                    return Err("Review cancelled".into());
                }
                let (choices, selected) = cache
                    .entry(change.original.clone())
                    .or_insert_with(|| spelling(&change.original, settings));
                change.choices.clone_from(choices);
                change.selected = *selected;
            }
            if change.message == "Repeated word" {
                // Drop only the extra copy, leaving the first word's formatting intact.
                let first = &change.choices[0];
                if matches!(
                    first.to_ascii_lowercase().as_str(),
                    "had" | "that" | "very" | "so" | "really"
                ) {
                    change.selected = None;
                }
                change.start += first.chars().count();
                change.original.drain(..first.len());
                change.choices[0].clear();
            }
            candidates.push(change);
        }
        if p.formula.is_some() || !p.chars.iter().any(|c| c.ch.is_alphabetic()) {
            continue;
        }
        let text = p.text();
        let parsed = harper_core::Document::new_plain_english_curated(&text);
        for lint in rules.lint(&parsed) {
            let original: String = lint.span.get_content(parsed.get_source()).iter().collect();
            let choices = lint
                .suggestions
                .iter()
                .map(|s| match s {
                    Suggestion::ReplaceWith(chars) => chars.iter().collect(),
                    Suggestion::Remove => String::new(),
                    Suggestion::InsertAfter(chars) => {
                        format!("{original}{}", chars.iter().collect::<String>())
                    }
                })
                .filter(|s| s != &original)
                .collect();
            candidates.push(Change::new(
                address,
                lint.span.start,
                original,
                choices,
                lint.message.replace('`', ""),
            ));
        }
        if candidates.is_empty() {
            continue;
        }
        let mut protected: Vec<bool> = p.chars.iter().map(|c| c.style.link.is_some()).collect();
        let mut ranges = proofing::network_ranges(&text).into_iter().peekable();
        for (n, (byte, _)) in text.char_indices().enumerate() {
            while ranges.next_if(|range| range.end <= byte).is_some() {}
            if ranges.peek().is_some_and(|r| r.contains(&byte)) {
                protected[n] = true;
            }
        }
        let mut boundary = vec![false; p.chars.len() + 1];
        let mut cursor = 0;
        boundary[0] = true;
        for g in text.graphemes(true) {
            cursor += g.chars().count();
            boundary[cursor] = true;
        }
        // A spelling correction takes priority over capitalising the misspelling.
        candidates.sort_by_key(|c| {
            (
                c.start,
                c.message != "Possible spelling error",
                c.choices.is_empty(),
                c.end(),
            )
        });
        // Combine sentence capitalisation with an article correction at the same offset.
        for index in 1..candidates.len() {
            let (earlier, later) = candidates.split_at_mut(index);
            let a = &mut earlier[index - 1];
            let b = &mut later[0];
            if a.start == b.start
                && a.original == b.original
                && matches!(a.original.as_str(), "a" | "an")
                && a.choices.len() == 1
                && b.choices.len() == 1
            {
                let article = if a.original == "a" { "An" } else { "A" };
                a.choices[0] = article.into();
                a.message = "Capitalise the sentence and correct the article".into();
            }
        }
        let mut last = 0;
        for mut c in candidates {
            let end = c.end();
            if c.start < last
                || end <= c.start
                || end > p.chars.len()
                || !boundary[c.start]
                || !boundary[end]
                || protected[c.start..end].contains(&true)
                || c.original.contains(['\n', '\r', '\t'])
            {
                continue;
            }
            let left = c.start.saturating_sub(32);
            let right = (end + 32).min(p.chars.len());
            c.context = p.chars[left..right].iter().map(|ch| ch.ch).collect();
            if left > 0 {
                c.context.insert(0, '…')
            }
            if right < p.chars.len() {
                c.context.push('…')
            }
            last = end;
            changes.push(c);
        }
    }
    Ok(changes)
}

impl Editor {
    pub(crate) fn apply_grammar(&mut self, changes: &[Change]) -> Result<usize, String> {
        type Edit = (std::ops::Range<usize>, Vec<StyledChar>);
        let mut edits = std::collections::BTreeMap::<Address, Vec<Edit>>::new();
        let mut count = 0;
        let stale = "The text changed. Run Autocorrect all again.";
        for c in changes {
            let Some(choice) = c.selected else { continue };
            let replacement = c.choices.get(choice).ok_or(stale)?;
            let p = self.doc.paragraph(c.address).ok_or(stale)?;
            let end = c.end();
            let chars = p.chars.get(c.start..end).ok_or(stale)?;
            if c.address.block == usize::MAX
                || p.formula.is_some()
                || chars.is_empty()
                || !chars.iter().map(|ch| ch.ch).eq(c.original.chars())
                || chars.iter().any(|ch| ch.style.link.is_some())
            {
                return Err(stale.into());
            }
            // Keep unchanged characters (and their per-character styles) on either side.
            let prefix = chars
                .iter()
                .zip(replacement.chars())
                .take_while(|(a, b)| a.ch == *b)
                .count();
            let new_len = replacement.chars().count();
            let suffix = chars[prefix..]
                .iter()
                .rev()
                .zip(replacement.chars().rev().take(new_len - prefix))
                .take_while(|(a, b)| a.ch == *b)
                .count();
            // Only trim on grapheme boundaries, including combining marks and ZWJ.
            let (prefix, suffix) = if c.original.is_ascii() && replacement.is_ascii() {
                (prefix, suffix)
            } else {
                (0, 0)
            };
            let mut range = c.start + prefix..end - suffix;
            let mut inserted: Vec<_> = replacement
                .chars()
                .skip(prefix)
                .take(new_len - prefix - suffix)
                .enumerate()
                .map(|(i, ch)| StyledChar {
                    ch,
                    style: chars[(prefix + i).min(chars.len() - 1)].style.clone(),
                })
                .collect();
            // Keep a whole word in the edit when adding an ending so annotations expand with it.
            if range.is_empty() && prefix > 0 {
                range.start -= 1;
                inserted.insert(0, chars[prefix - 1].clone());
            }
            let group = edits.entry(c.address).or_default();
            if group.last().is_some_and(|(r, _)| r.end > range.start) {
                return Err(stale.into());
            }
            group.push((range, inserted));
            count += 1;
        }
        if count == 0 {
            return Ok(0);
        }
        let revision = self.revision;
        self.transaction(|e| {
            for (address, group) in edits {
                for pos in [&mut e.caret, &mut e.anchor] {
                    if pos.address != address {
                        continue;
                    }
                    for (range, inserted) in group.iter().rev() {
                        if pos.offset >= range.end {
                            pos.offset = pos.offset - range.len() + inserted.len()
                        } else if pos.offset > range.start {
                            pos.offset = range.start + inserted.len()
                        }
                    }
                }
                e.doc
                    .paragraph_mut(address)
                    .expect("validated paragraph")
                    .replace_many(group);
            }
        });
        if self.revision == revision {
            return Err("Could not apply changes. Check editing access.".into());
        }
        self.sync_style();
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_names_fabric_and_clock_times() {
        let mut e = Editor::new(Document::new("Review"));
        e.insert("Rebecca wore georgette at 3 p.m. and Georgette arrived at 8 a.m.");
        for language in [
            proofing::English::Australian,
            proofing::English::American,
            proofing::English::British,
        ] {
            let settings = autocorrect::Settings {
                language,
                ..Default::default()
            };
            let changes = review(&e.doc, &[], &settings, &|| false).unwrap();
            assert!(changes.is_empty(), "{changes:?}");
            assert!(language.correctly_spelled("Rebecca's"));
            assert!(!language.correctly_spelled("qzxqzz"));
        }
    }

    #[test]
    fn review_matches_red_underlines_and_respects_exceptions() {
        let mut e = Editor::new(Document::new("Review"));
        e.insert("I didnt care about awhatveer happened. I didnt mind.");
        let before = e.doc.clone();
        let settings = autocorrect::Settings::default();
        let changes = review(&e.doc, &[], &settings, &|| false).unwrap();
        assert_eq!(changes.len(), 3, "{changes:?}");
        assert_eq!(e.apply_grammar(&changes).unwrap(), 3, "{changes:?}");
        assert_eq!(
            e.doc.text(),
            "I didn't care about whatever happened. I didn't mind."
        );
        e.undo();
        assert_eq!(e.doc, before);
        let mut blocked = settings.clone();
        blocked.remember("awhatveer", "whatever", true);
        assert_eq!(spelling("awhatveer", &blocked).1, None);
        assert!(spelling("qzxqzz", &settings).1.is_none());
        let exceptions = review(
            &e.doc,
            &["didnt".into(), "awhatveer".into()],
            &settings,
            &|| false,
        )
        .unwrap();
        assert!(exceptions.is_empty(), "{exceptions:?}");
    }

    #[test]
    fn review_active_tab_with_cells_and_undo() {
        let mut e = Editor::new(Document::new("Review"));
        e.insert("They is wrong.");
        e.add_tab();
        e.insert("She are ready. I should of left. This is a apple. 😀 We was late.");
        e.doc.blocks.push(Block::Table(vec![vec![
            Paragraph::from_text("I have the the book."),
            Paragraph::from_text("They is here."),
        ]]));
        let before = e.doc.clone();
        let changes = review(&e.doc, &[], &Default::default(), &|| false).unwrap();
        let count = e.apply_grammar(&changes).unwrap();
        assert!(count >= 6, "{changes:?}");
        assert_eq!(
            e.doc.paragraph(Address::default()).unwrap().text(),
            "She is ready. I should have left. This is an apple. 😀 We were late.",
            "{changes:?}"
        );
        let Block::Table(rows) = &e.doc.blocks[1] else {
            panic!()
        };
        assert_eq!(rows[0][0].text(), "I have the book.");
        assert_eq!(rows[0][1].text(), "They are here.");
        assert_eq!(e.doc.tab_blocks(0), before.tab_blocks(0));
        e.undo();
        assert_eq!(e.doc, before);
    }

    #[test]
    fn stale_batch_protected_text_and_selection() {
        let mut e = Editor::new(Document::new("Grammar"));
        e.insert("She are ready. They is here. https://example.org/i");
        let mut linked = Paragraph::from_text("She are here.");
        for c in &mut linked.chars {
            c.style.link = Some("https://example.org".into());
        }
        e.doc.blocks.push(Block::Paragraph(linked));
        let mut cell = Paragraph::from_text("We is ready.");
        cell.formula = Some(TableFormula {
            expression: "SUM(ABOVE)".into(),
            decimals: None,
            word_number_format: None,
        });
        e.doc.blocks.push(Block::Table(vec![vec![cell]]));
        let mut changes = review(&e.doc, &[], &Default::default(), &|| false).unwrap();
        assert_eq!(changes.len(), 2, "{changes:?}");
        assert!(changes.iter().all(|c| c.address.block == 0));
        changes[0].selected = None;
        let end = e.caret;
        assert_eq!(e.apply_grammar(&changes).unwrap(), 1);
        assert_eq!(e.caret.offset, end.offset + 1);
        assert!(e.doc.text().starts_with("She are ready. They are here."));
        changes[0].selected = Some(0);
        let before = e.doc.clone();
        assert!(e.apply_grammar(&changes).is_err());
        assert_eq!(e.doc, before);
        assert!(review(&e.doc, &[], &Default::default(), &|| true).is_err());
    }
}
