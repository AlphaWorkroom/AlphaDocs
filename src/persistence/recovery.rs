//! Durable, versioned recovery copies. All functions accept an explicit profile root.
use super::*;

fn stamp_at(captured: SystemTime) -> String {
    static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let ms = captured
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!(
        "{ms:020}-{:010}",
        SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
pub fn checkpoint(root: &Path, doc: &Document) -> Result<(), String> {
    checkpoint_at(root, doc, SystemTime::now())
}
pub fn checkpoint_at(root: &Path, doc: &Document, captured: SystemTime) -> Result<(), String> {
    let bytes = super::document_bytes(doc)?;
    checkpoint_bytes_at(root, doc, &bytes, captured)
}
pub(super) fn checkpoint_bytes(root: &Path, doc: &Document, bytes: &[u8]) -> Result<(), String> {
    checkpoint_bytes_at(root, doc, bytes, SystemTime::now())
}
fn checkpoint_bytes_at(
    root: &Path,
    doc: &Document,
    bytes: &[u8],
    captured: SystemTime,
) -> Result<(), String> {
    if !Document::valid_id(&doc.id) {
        return Err("Invalid recovery document ID".into());
    }
    let directory = root.join("recovery").join(&doc.id);
    atomic_write(
        &directory.join(format!("{}.adocs", stamp_at(captured))),
        bytes,
    )?;
    let mut files = versions(root, &doc.id);
    // Keep 30 independent generations, never remove the only durable copy.
    files.reverse();
    let remove = files.len().saturating_sub(30);
    for path in files.into_iter().take(remove) {
        if let Err(error) = fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("Recovery retention: {error}"));
        }
    }
    Ok(())
}
pub fn versions(root: &Path, id: &str) -> Vec<PathBuf> {
    if !Document::valid_id(id) {
        return vec![];
    }
    let mut files: Vec<_> = fs::read_dir(root.join("recovery").join(id))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_native_path(path))
        .collect();
    files.sort_by(|a, b| b.cmp(a));
    files
}
/// Promote newer crash copies at startup. Corrupt originals are retained separately.
pub fn restore(root: &Path) -> Result<usize, String> {
    restore_with_cache(root, &mut std::collections::HashMap::new())
}
pub fn restore_with_cache(
    root: &Path,
    loaded: &mut std::collections::HashMap<PathBuf, Document>,
) -> Result<usize, String> {
    let mut restored = 0;
    let directory = match fs::read_dir(root.join("recovery")) {
        Ok(directory) => directory,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("Cannot read recovery directory: {error}")),
    };
    for entry in directory {
        let entry = entry.map_err(|error| format!("Cannot read recovery entry: {error}"))?;
        let id = entry.file_name().to_string_lossy().into_owned();
        if !Document::valid_id(&id) || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let target = root.join("documents").join(format!("{id}.adocs"));
        if !target.exists() && root.join("trash").join(format!("{id}.adocs")).exists() {
            continue;
        }
        let modified = fs::metadata(&target).and_then(|meta| meta.modified()).ok();
        let current = load_document(&target).ok();
        if let Some(doc) = &current {
            loaded.insert(target.clone(), doc.clone());
        }
        let mut recovered = None;
        for path in versions(root, &id) {
            // Capture time, not worker completion time: an old background
            // snapshot must never supersede a newer manual save.
            let newer = modified.is_none_or(|saved| {
                capture_millis(&path).is_some_and(|captured| {
                    captured
                        > saved
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis()
                })
            });
            if current.is_some() && !newer {
                continue;
            }
            if let Ok(doc) = load_document(&path)
                && doc.id == id
            {
                recovered = Some(doc);
                break;
            }
        }
        if let Some(doc) = recovered {
            if current.as_ref() == Some(&doc) {
                continue;
            }
            if target.exists() {
                // Preserve the pre-recovery version, including any corrupt bytes.
                let previous = target
                    .with_extension(format!("before-recovery-{}", stamp_at(SystemTime::now())));
                fs::copy(&target, &previous)
                    .map_err(|e| format!("Cannot preserve pre-recovery file: {e}"))?;
            }
            save_document(&doc, &target)?;
            loaded.insert(target, doc);
            restored += 1;
        }
    }
    Ok(restored)
}

pub(super) fn capture_millis(path: &Path) -> Option<u128> {
    path.file_stem()?.to_str()?.split('-').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deleted_documents_are_not_resurrected_and_failed_backups_leave_saved_bytes_unchanged() {
        let doc = Document::new("Keep in trash");
        let root = std::env::temp_dir().join(format!("alphadocs-recovery-trash-{}", doc.id));
        checkpoint(&root, &doc).unwrap();
        let trash = root.join("trash").join(format!("{}.adocs", doc.id));
        save_document(&doc, &trash).unwrap();
        assert_eq!(restore(&root).unwrap(), 0);
        assert!(!root.join("documents").exists());
        let other = Document::new("Failed backup");
        let library = root.join("documents").join(format!("{}.adocs", other.id));
        save_document(&other, &library).unwrap();
        let before = fs::read(&library).unwrap();
        fs::write(root.join("recovery").join(&other.id), b"blocked directory").unwrap();
        assert!(checkpoint(&root, &other).is_err());
        assert_eq!(fs::read(&library).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn slow_old_checkpoint_never_replaces_a_newer_saved_version() {
        let root =
            std::env::temp_dir().join(format!("alphadocs-recovery-order-{}", Document::new("").id));
        let mut doc = Document::new("Newest manual save");
        let old = doc.clone();
        doc.paragraph_mut(crate::model::Address::default())
            .unwrap()
            .chars = crate::model::Paragraph::from_text("Keep the newest writing").chars;
        let path = root.join("documents").join(format!("{}.adocs", doc.id));
        save_document(&doc, &path).unwrap();
        checkpoint_at(
            &root,
            &old,
            SystemTime::now() - std::time::Duration::from_secs(60),
        )
        .unwrap();
        assert_eq!(restore(&root).unwrap(), 0);
        assert_eq!(load_document(&path).unwrap(), doc);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn crash_copies_recover_unsaved_documents_and_preserve_corrupt_and_previous_versions() {
        let root =
            std::env::temp_dir().join(format!("alphadocs-recovery-{}", Document::new("").id));
        let mut doc = Document::new("Never manually saved");
        doc.paragraph_mut(crate::model::Address::default())
            .unwrap()
            .chars = crate::model::Paragraph::from_text("First draft café").chars;
        checkpoint(&root, &doc).unwrap();
        assert_eq!(restore(&root).unwrap(), 1);
        let library = root.join("documents").join(format!("{}.adocs", doc.id));
        assert_eq!(load_document(&library).unwrap(), doc);
        doc.paragraph_mut(crate::model::Address::default())
            .unwrap()
            .chars = crate::model::Paragraph::from_text("Unsaved second draft 😀").chars;
        checkpoint(&root, &doc).unwrap();
        fs::write(&library, b"interrupted/corrupt original").unwrap();
        let newest = versions(&root, &doc.id)[0].clone();
        // An invalid newest backup must not hide the preceding valid generation.
        atomic_write(
            &newest.with_file_name("99999999999999999999-0000000000.adocs"),
            b"bad backup",
        )
        .unwrap();
        assert_eq!(restore(&root).unwrap(), 1);
        assert_eq!(load_document(&library).unwrap(), doc);
        assert!(
            fs::read_dir(library.parent().unwrap())
                .unwrap()
                .flatten()
                .any(|entry| fs::read(entry.path()).unwrap() == b"interrupted/corrupt original")
        );
        let previous = versions(&root, &doc.id)
            .into_iter()
            .filter_map(|path| load_document(&path).ok())
            .collect::<Vec<_>>();
        assert_eq!(previous.len(), 2);
        assert_eq!(restore(&root).unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn retention_is_bounded_and_all_remaining_generations_are_readable() {
        let doc = Document::new("Retention");
        let root = std::env::temp_dir().join(format!("alphadocs-retention-{}", doc.id));
        for _ in 0..34 {
            checkpoint(&root, &doc).unwrap();
        }
        let copies = versions(&root, &doc.id);
        assert_eq!(copies.len(), 30);
        for path in copies {
            assert_eq!(load_document(&path).unwrap(), doc);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
