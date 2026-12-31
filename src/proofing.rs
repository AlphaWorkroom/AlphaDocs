//! Offline English spelling and conservative grammar rules. No document text leaves the device.
use crate::{engine::Editor, model::*};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};
use unicode_segmentation::UnicodeSegmentation;
#[derive(Clone, Debug)]
pub struct Issue {
    pub address: Address,
    pub start: usize,
    pub end: usize,
    pub original: String,
    pub message: &'static str,
    pub suggestions: Vec<String>,
    pub grammar: bool,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum English {
    #[default]
    Australian,
    British,
    American,
}
impl English {
    pub fn label(self) -> &'static str {
        match self {
            Self::Australian => "Australian English",
            Self::British => "British English",
            Self::American => "American English",
        }
    }
    fn dictionary(self) -> Result<&'static spellbook::Dictionary, String> {
        // SCOWL 2020.12.07 (dictionary-en-gb 3.0.0 and dictionary-en 4.0.0)
        // uses the same byte-identical affix file for all three lists.
        type Cache = OnceLock<Result<spellbook::Dictionary, String>>;
        static AU: Cache = OnceLock::new();
        static GB: Cache = OnceLock::new();
        static US: Cache = OnceLock::new();
        let (cache, words) = match self {
            Self::Australian => (&AU, include_str!("../assets/proofing/index.dic")),
            Self::British => (&GB, include_str!("../assets/proofing/en_GB.dic")),
            Self::American => (&US, include_str!("../assets/proofing/en_US.dic")),
        };
        cache
            .get_or_init(|| {
                spellbook::Dictionary::new(include_str!("../assets/proofing/index.aff"), words)
                    .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    pub(crate) fn all_suggestions(self, word: &str) -> Result<Vec<String>, String> {
        let mut list = vec![];
        self.dictionary()?
            .suggest(&word.replace('’', "'"), &mut list);
        Ok(list)
    }
    pub fn suggestions(self, word: &str) -> Result<Vec<String>, String> {
        let mut list = self.all_suggestions(word)?;
        list.truncate(6);
        Ok(list)
    }
    // Supplement the regional spelling lists with shared vocabulary and names
    // from the offline grammar dictionary. Keep regional variants with SCOWL.
    fn supplemental(word: &str) -> bool {
        use harper_core::{Dictionary, FstDictionary};
        static EXTRA: OnceLock<HashSet<&'static str>> = OnceLock::new();
        let base = word
            .strip_suffix("'s")
            .or_else(|| word.strip_suffix("’s"))
            .unwrap_or(word);
        let extra = EXTRA.get_or_init(|| {
            include_str!("../assets/proofing/supplement.txt")
                .lines()
                .collect()
        });
        if base.len() <= 128 && extra.contains(base.to_lowercase().as_str()) {
            return true;
        }
        if base.len() < 3 || base.len() > 128 {
            return false;
        }
        FstDictionary::curated()
            .get_word_metadata_str(base)
            .is_some_and(|m| m.dialects.is_empty())
    }
    pub(crate) fn correctly_spelled(self, word: &str) -> bool {
        self.dictionary().is_ok_and(|d| d.check(word)) || Self::supplemental(word)
    }
    pub fn check(self, doc: &Document, ignored: &[String]) -> Result<Vec<Issue>, String> {
        check_document(doc, ignored, self, true, &|| false)
    }
}
pub fn check(doc: &Document, ignored: &[String]) -> Result<Vec<Issue>, String> {
    English::default().check(doc, ignored)
}
pub fn markers(doc: &Document, ignored: &[String]) -> Result<Vec<Issue>, String> {
    markers_cancellable(doc, ignored, English::default(), &|| false)
}
pub(crate) fn markers_cancellable(
    doc: &Document,
    ignored: &[String],
    language: English,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<Issue>, String> {
    check_document(doc, ignored, language, false, cancelled)
}
pub fn suggestions(word: &str) -> Result<Vec<String>, String> {
    English::default().suggestions(word)
}
fn check_document(
    doc: &Document,
    ignored: &[String],
    language: English,
    with_suggestions: bool,
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<Issue>, String> {
    if cancelled() {
        return Err("Proofing cancelled".into());
    }
    let dictionary = language.dictionary()?;
    let ignored: HashSet<_> = ignored.iter().map(|w| w.to_lowercase()).collect();
    let mut issues = vec![];
    let mut cache: HashMap<String, Vec<String>> = HashMap::new();
    for address in doc.addresses() {
        if cancelled() {
            return Err("Proofing cancelled".into());
        }
        let Some(p) = doc.paragraph(address) else {
            continue;
        };
        let text = p.text();
        let network = network_ranges(&text);
        let mut scanned_byte = 0;
        let mut scalar_offset = 0;
        let words: Vec<_> = text
            .unicode_word_indices()
            .filter(|(_, w)| w.chars().any(char::is_alphabetic))
            .map(|(byte, word)| {
                scalar_offset += text[scanned_byte..byte].chars().count();
                let start = scalar_offset;
                scalar_offset += word.chars().count();
                scanned_byte = byte + word.len();
                (byte, word, start)
            })
            .collect();
        for (index, &(byte, word, start)) in words.iter().enumerate() {
            if index % 128 == 0 && cancelled() {
                return Err("Proofing cancelled".into());
            }
            if network.iter().any(|r| r.contains(&byte))
                || p.chars
                    .iter()
                    .skip(start)
                    .take(word.chars().count())
                    .any(|c| c.style.link.is_some())
            {
                continue;
            }
            let end = start + word.chars().count();
            let normal = word.replace('’', "'");
            let prefix = words.get(index + 1).is_some_and(|&(next, _, _)| {
                matches!(
                    normal.to_ascii_lowercase().as_str(),
                    "pre"
                        | "post"
                        | "non"
                        | "re"
                        | "co"
                        | "mid"
                        | "sub"
                        | "super"
                        | "anti"
                        | "pro"
                        | "inter"
                        | "intra"
                        | "multi"
                        | "over"
                        | "under"
                ) && matches!(
                    &text[byte + word.len()..next],
                    "-" | "\u{2010}" | "\u{2011}"
                )
            });
            if !ignored.contains(&normal.to_lowercase())
                && !prefix
                && !normal.chars().any(char::is_numeric)
                && !dictionary.check(&normal)
                && !English::supplemental(&normal)
            {
                let suggestions = cache.entry(normal.clone()).or_insert_with(|| {
                    let mut list = vec![];
                    if with_suggestions {
                        dictionary.suggest(&normal, &mut list);
                    }
                    list.truncate(6);
                    list
                });
                issues.push(Issue {
                    address,
                    start,
                    end,
                    original: word.into(),
                    message: "Possible spelling error",
                    suggestions: suggestions.clone(),
                    grammar: false,
                });
            }
            let previous = index.checked_sub(1).map(|i| words[i]);
            if let Some((prev_byte, prev, prev_start)) = previous {
                let gap = &text[prev_byte + prev.len()..byte];
                if !gap.is_empty()
                    && gap.chars().all(char::is_whitespace)
                    && prev.eq_ignore_ascii_case(word)
                {
                    let start = prev_start;
                    issues.push(Issue {
                        address,
                        start,
                        end,
                        original: text[prev_byte..byte + word.len()].into(),
                        message: "Repeated word",
                        suggestions: vec![prev.into()],
                        grammar: true,
                    });
                }
                if gap.chars().all(char::is_whitespace) {
                    let replacement =
                        match (prev.to_lowercase().as_str(), normal.to_lowercase().as_str()) {
                            ("he" | "she" | "it", "are") => Some("is"),
                            ("i", "is" | "are") => Some("am"),
                            ("we" | "they" | "you", "is") => Some("are"),
                            ("he" | "she" | "it", "have") => Some("has"),
                            ("i" | "we" | "they" | "you", "has") => Some("have"),
                            ("he" | "she" | "it", "do") => Some("does"),
                            ("i" | "we" | "they" | "you", "does") => Some("do"),
                            ("he" | "she" | "it", "don't") => Some("doesn't"),
                            ("i" | "we" | "they" | "you", "doesn't") => Some("don't"),
                            ("we" | "they" | "you", "was") => Some("were"),
                            _ => None,
                        };
                    if let Some(replacement) = replacement {
                        issues.push(Issue {
                            address,
                            start,
                            end,
                            original: word.into(),
                            message: "Check subject–verb agreement",
                            suggestions: vec![if word.contains('’') {
                                replacement.replace('\'', "’")
                            } else {
                                replacement.into()
                            }],
                            grammar: true,
                        });
                    }
                    let article = prev.to_lowercase();
                    let noun = word.to_lowercase();
                    let vowel = noun.starts_with(['a', 'e', 'i', 'o', 'u']);
                    let exception = noun.starts_with("uni")
                        || noun.starts_with("use")
                        || noun.starts_with("one")
                        || noun.starts_with("euro");
                    let silent_h = ["hour", "honest", "honour", "heir"]
                        .iter()
                        .any(|s| noun.starts_with(s));
                    if (article == "a" && ((vowel && !exception) || silent_h))
                        || (article == "an" && ((!vowel && !silent_h) || exception))
                    {
                        let replacement = if article == "a" { "an" } else { "a" };
                        let replacement = if prev.starts_with(char::is_uppercase) {
                            format!("{}{}", replacement[..1].to_uppercase(), &replacement[1..])
                        } else {
                            replacement.into()
                        };
                        let start = prev_start;
                        issues.push(Issue {
                            address,
                            start,
                            end: start + prev.chars().count(),
                            original: prev.into(),
                            message: "Check the indefinite article",
                            suggestions: vec![replacement],
                            grammar: true,
                        });
                    }
                }
            }
            if word == "i" {
                issues.push(Issue {
                    address,
                    start,
                    end,
                    original: word.into(),
                    message: "Capitalise the pronoun I",
                    suggestions: vec!["I".into()],
                    grammar: true,
                });
            }
        }
    }
    issues.sort_by_key(|i| (i.address, i.start, !i.grammar));
    Ok(issues)
}
/// Byte spans are used only for lexical exclusion; issue positions remain scalars.
pub(crate) fn network_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    for part in text.split_inclusive(char::is_whitespace) {
        let token = part.trim().trim_matches(|c: char| {
            matches!(
                c,
                '(' | ')' | '[' | ']' | '<' | '>' | '"' | '\'' | ',' | ';' | '!' | '?' | '.'
            )
        });
        let host = token.split(['/', '?', '#']).next().unwrap_or("");
        let domain = host
            .rsplit('@')
            .next()
            .unwrap_or(host)
            .split(':')
            .next()
            .unwrap_or("");
        let labels: Vec<_> = domain.split('.').collect();
        let valid_domain = labels.len() >= 2
            && labels.iter().all(|s| {
                !s.is_empty()
                    && s.len() <= 63
                    && !s.starts_with('-')
                    && !s.ends_with('-')
                    && s.chars().all(|c| c.is_alphanumeric() || c == '-')
            })
            && labels
                .last()
                .is_some_and(|s| s.len() >= 2 && s.chars().all(char::is_alphabetic));
        if token.starts_with("https://") || token.starts_with("http://") || valid_domain {
            ranges.push(offset..offset + part.len());
        }
        offset += part.len();
    }
    ranges
}
pub fn replace(editor: &mut Editor, issue: &Issue, replacement: &str) -> bool {
    let Some(p) = editor.doc.paragraph(issue.address) else {
        return false;
    };
    let actual: String = p
        .chars
        .iter()
        .skip(issue.start)
        .take(issue.end.saturating_sub(issue.start))
        .map(|c| c.ch)
        .collect();
    if actual != issue.original
        || p.snap(issue.start) != issue.start
        || p.snap(issue.end) != issue.end
    {
        return false;
    }
    editor.anchor = Position {
        address: issue.address,
        offset: issue.start,
    };
    editor.caret = Position {
        address: issue.address,
        offset: issue.end,
    };
    editor.sync_style();
    editor.paste(replacement, true);
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domains_links_and_hyphenated_prefixes_are_not_spelling_errors() {
        let mut doc = Document::new("Proofing exclusions");
        doc.blocks = vec![Block::Paragraph(Paragraph::from_text(
            "😀 northernbeachespokemon.com.au https://example.org/mispeling person@example.com Pre-Launch pre-launch Post‑Launch Pre-mispeling teh",
        ))];
        let issues = markers(&doc, &[]).unwrap();
        assert_eq!(
            issues
                .iter()
                .map(|i| i.original.as_str())
                .collect::<Vec<_>>(),
            ["mispeling", "teh"]
        );
        for issue in &issues {
            assert_eq!(
                doc.paragraph(issue.address)
                    .unwrap()
                    .text()
                    .chars()
                    .skip(issue.start)
                    .take(issue.end - issue.start)
                    .collect::<String>(),
                issue.original
            );
        }
        let mut linked = Paragraph::from_text("mispeling");
        for c in &mut linked.chars {
            c.style.link = Some("https://example.org".into());
        }
        doc.blocks = vec![Block::Paragraph(linked)];
        assert!(markers(&doc, &[]).unwrap().is_empty());
    }
    #[test]
    fn extended_vocabulary() {
        let words = "Rebecca Rebekah Georgette Georgina Georgia Bethany Annabelle Annabel Isobel Isabelle Isabella
Eloise Eloïse Evangeline Evie Genevieve Geneviève Madeleine Madeline Maeve Siobhan Siobhán
Sinead Sinéad Saoirse Niamh Aoife Aisling Cillian Eoin Declan Ronan Rhys Rhiannon Imogen
Matilda Harriet Florence Amelia Charlotte Olivia Grace Chloe Chloë Zoë Zoe Mia Ava Isla Freya
Willow Poppy Aria Athena Aurora Elodie Élodie Daphne Penelope Beatrice Beatrix Delilah Ophelia
Cordelia Adeline Adelaide Evelyn Eleanor Eliza Lila Lilah Layla Hazel Scarlett Violet Iris
Margot Audrey Clara Esme Esmé Anya Natalia Anastasia Luca Lucas Liam Noah Oliver Theodore Theo
Archie Henry Elijah Jasper Finn Felix Asher Ezra Elias Sebastian Gabriel Julian Dominic
Nathaniel Benjamin Xavier Alexander Zachary Zachariah Aaliyah Amira Leila Fatima Yusuf Mohammed
Muhammad Aisha Priya Anjali Rohan Arjun Mei Hiroshi Akira Yuki georgette chiffon organza
organdy taffeta tulle charmeuse habotai dupioni shantung brocade damask jacquard bouclé boucle
chenille muslin calico poplin lawn voile batiste chambray seersucker corduroy velveteen
gabardine crepe crêpe sateen satin twill herringbone houndstooth gingham broderie anglaise
guipure macramé appliqué applique embroidery needlepoint haberdashery millinery corsetry
smocking ruching shirring pintuck pintucks godet godets gusset gussets interfacing overlocker
overlock serger topstitch topstitching backstitch seamstress dressmaker dressmaking underlining
bodice petticoat crinoline bias waistband buttonhole buttonholes selvedge selvage scalloping
scalloped quilting whipstitch slipstitch lockstitch unpicker seamwork seamline bobbin bobbins
presser elastane lyocell viscose cashmere mohair alpaca merino foreshadowing backstory
worldbuilding protagonist antagonist deuteragonist antihero antiheroine narrator omniscient
epilogue prologue denouement dénouement bildungsroman novella subtext soliloquy monologue
metonymy synecdoche hyperbole alliteration enjambment caesura allegory anaphora onomatopoeia
juxtaposition exposition flashback subplot cliffhanger cliffhangers trope tropes metafiction
dystopian dystopia steampunk cyberpunk romantasy fantasy fanfiction manuscript typesetting
copyediting proofreading ellipsis ellipses dialogue punctuation pseudonym eponym prose
thesaurus oxymoron petrichor susurrus liminal ethereal ephemeral iridescent incandescent
effervescent efflorescence diaphanous mellifluous ineffable serendipity melancholy wistful
nostalgia verdant cerulean vermilion chartreuse mauve lilac umber alabaster filigree gossamer
chiaroscuro silhouette cobblestone balustrade architrave portico mezzanine vestibule alcove
clerestory crenellated parapet battlement gargoyle apothecary alchemist grimoire runes sigil
sigils fae faerie faeries revenant necromancer sorceress spellcaster spellbook enchantress
shapeshifter werewolf lycanthrope Hobart Tasmania Launceston Devonport Burnie Huon Derwent
Tamar Bruny Freycinet Bicheno Strahan Ulverstone Wynyard Deloraine Queenstown Tasmanian
Tasmanians Melbourne Brisbane Canberra Sydney Perth Darwin Geelong Wollongong Newcastle
Ballarat Bendigo Cairns Toowoomba koala wombat quokka echidna kookaburra platypus wallaby
cockatoo lorikeet banksia eucalyptus wattle bottlebrush waratah a.m. p.m. A.M. P.M. e.g. i.e.
Ph.D. B.A. M.A. M.D. B.Sc. M.Sc. U.S. U.K. U.S.A. A.D. B.C. B.C.E. C.E. etc. Dr. Mrs. Ms. Prof.
Jr. Sr. Ltd. Pty. Inc. approx. dept. est. vs. Rebecca’s Siobhán’s overlockers grimoires";
        let mut doc = Document::new("Vocabulary");
        doc.blocks = vec![Block::Paragraph(Paragraph::from_text(words))];
        for language in [English::Australian, English::British, English::American] {
            let issues = markers_cancellable(&doc, &[], language, &|| false).unwrap();
            assert!(issues.iter().all(|i| i.grammar), "{language:?} {issues:?}");
            for typo in ["teh", "recieve", "georjette", "Rebeccca", "petrichorr"] {
                assert!(!language.correctly_spelled(typo), "{language:?} {typo}");
            }
            assert_eq!(
                language.correctly_spelled("ochre"),
                language != English::American
            );
        }
    }

    #[test]
    fn offline_spelling_grammar_unicode_table_replacement_and_undo() {
        let mut doc = Document::new("Proofing");
        doc.blocks = vec![
            Block::Paragraph(Paragraph::from_text(
                "😀 This is teh test. She are ready. A apple. the the i",
            )),
            Block::Table(vec![vec![Paragraph::from_text("mispeling")]]),
        ];
        let issues = check(&doc, &[]).unwrap();
        let typo = issues.iter().find(|i| i.original == "teh").unwrap();
        assert!(typo.suggestions.iter().any(|s| s == "the"));
        assert_eq!(typo.start, 10);
        assert!(issues.iter().any(|i| i.message == "Repeated word"));
        assert!(
            issues
                .iter()
                .any(|i| i.original == "are" && i.suggestions == ["is"])
        );
        assert!(issues.iter().any(|i| i.address.block == 1));
        let mut editor = Editor::new(doc.clone());
        assert!(replace(&mut editor, typo, "the"));
        assert!(!replace(&mut editor, typo, "the"));
        editor.undo();
        assert_eq!(editor.doc, doc);
        assert!(
            !check(&doc, &["teh".into()])
                .unwrap()
                .iter()
                .any(|i| i.original == "teh")
        );
    }
}
