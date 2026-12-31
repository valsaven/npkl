use std::fs;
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

        if entry.file_name() != "node_modules" {
            continue;
        }
        // walkdir reports symlinks and Windows junctions as symlinks even when
        // they point at a directory, so resolve those before deciding.
        let file_type = entry.file_type();
        let is_dir = file_type.is_dir()
            || (file_type.is_symlink()
                && fs::metadata(entry.path()).is_ok_and(|m| m.file_type().is_dir()));
        if is_dir {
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

    #[cfg(windows)]
    #[test]
    fn finds_junction_node_modules_but_not_dangling_ones() {
        let root = temp_dir("npkl_scan_test_junction");
        let target = root.join("target");
        std::fs::create_dir_all(&target).unwrap();
        let junction = root.join("node_modules");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                junction.to_str().unwrap(),
                target.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink failed");

        // A junction whose target does not exist must be ignored.
        std::fs::create_dir_all(root.join("holder")).unwrap();
        let dangling = root.join("holder").join("node_modules");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                dangling.to_str().unwrap(),
                root.join("gone").to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink dangling failed");

        let (paths, errors) = find_node_modules(&root);
        assert_eq!(errors, 0);
        assert_eq!(paths, vec![junction]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
