use std::path::Path;
use walkdir::WalkDir;

/// Total size of the regular files under `path`, plus the number of entries
/// that could not be read (walk errors and metadata errors). Ignored entries
/// make the total understated, so callers should surface the count.
pub fn get_path_size(path: &Path) -> (u64, usize) {
    let mut size = 0u64;
    let mut errors = 0usize;
    for entry in WalkDir::new(path) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                errors += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        match entry.metadata() {
            Ok(metadata) => size += metadata.len(),
            Err(_) => errors += 1,
        }
    }
    (size, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_regular_files_only() {
        let root = std::env::temp_dir().join("npkl_size_test");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.txt"), vec![0u8; 10]).unwrap();
        std::fs::write(root.join("sub").join("b.txt"), vec![0u8; 5]).unwrap();

        let (size, errors) = get_path_size(&root);
        assert_eq!((size, errors), (15, 0));
        let _ = std::fs::remove_dir_all(&root);
    }
}
