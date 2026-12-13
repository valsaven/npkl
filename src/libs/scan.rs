use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Find every `node_modules` directory under `root` (the root itself excluded).
/// Returns the found paths and the number of entries that could not be read,
/// usually because of permissions.
pub fn find_node_modules(root: &Path) -> (Vec<PathBuf>, usize) {
    let mut paths = Vec::new();
    let mut errors = 0;
    let mut walk_iter = WalkDir::new(root).min_depth(1).into_iter();
    while let Some(entry) = walk_iter.next() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                errors += 1;
                continue;
            }
        };

        if entry.file_type().is_dir() && entry.file_name() == "node_modules" {
            paths.push(entry.path().to_path_buf());
            // Do not descend: a nested node_modules belongs to this one.
            walk_iter.skip_current_dir();
        }
    }
    (paths, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn finds_every_node_modules_without_descending_into_them() {
        let root = temp_dir("npkl_scan_test_find");
        std::fs::create_dir_all(root.join("a").join("node_modules").join("pkg")).unwrap();
        // A node_modules nested inside another one must not be double-counted.
        std::fs::create_dir_all(root.join("b").join("node_modules").join("node_modules")).unwrap();
        std::fs::create_dir_all(root.join("c").join("other")).unwrap();

        let (paths, errors) = find_node_modules(&root);
        assert_eq!(errors, 0);
        assert_eq!(paths.len(), 2);
        assert!(paths.iter().all(|p| p.ends_with("node_modules")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ignores_similar_names() {
        let root = temp_dir("npkl_scan_test_similar");
        std::fs::create_dir_all(root.join("node_modulez")).unwrap();
        std::fs::create_dir_all(root.join("node_mod")).unwrap();
        std::fs::create_dir_all(root.join("mynode_modules")).unwrap();

        let (paths, errors) = find_node_modules(&root);
        assert_eq!(errors, 0);
        assert!(paths.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_root_is_not_reported_even_when_named_node_modules() {
        let parent = temp_dir("npkl_scan_test_rootname");
        let root = parent.join("node_modules");
        std::fs::create_dir_all(root.join("x")).unwrap();

        // min_depth(1) excludes the scan root itself.
        let (paths, errors) = find_node_modules(&root);
        assert_eq!(errors, 0);
        assert!(paths.is_empty());
        let _ = std::fs::remove_dir_all(&parent);
    }
}
