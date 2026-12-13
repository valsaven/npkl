mod libs;

use crate::libs::node_item::NodeItem;
use dialoguer::{MultiSelect, console::Term, theme::ColorfulTheme};
use indicatif::{ProgressBar, ProgressStyle};
use libs::get_path_size::get_path_size;
use libs::print_logo::print_logo;
use std::fs;
use std::path::PathBuf;

/// Delete every listed directory, continuing past failures.
/// Returns how many succeeded and the (path, error) of each failure.
fn delete_node_modules<'a>(
    items: impl IntoIterator<Item = &'a NodeItem>,
) -> (usize, Vec<(PathBuf, std::io::Error)>) {
    let mut deleted = 0;
    let mut errors = Vec::new();
    for item in items {
        match fs::remove_dir_all(&item.path) {
            Ok(()) => deleted += 1,
            Err(err) => errors.push((item.path.clone(), err)),
        }
    }
    (deleted, errors)
}

fn main() -> std::io::Result<()> {
    print_logo();

    let mut path: Option<PathBuf> = None;
    let mut sort_by_size = true;
    let mut no_more_opts = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        // Flags are matched on the UTF-8 view; a non-UTF-8 argument falls through
        // to the positional branch and is kept verbatim as a path.
        let arg_str = arg.to_str();
        if no_more_opts {
            if path.is_some() {
                eprintln!("Usage: npkl [path] [--sort size|path] [--]");
                std::process::exit(2);
            }
            path = Some(PathBuf::from(arg));
            continue;
        }
        if arg_str == Some("--") {
            no_more_opts = true;
            continue;
        }
        if arg_str == Some("--sort") || arg_str.is_some_and(|s| s.starts_with("--sort=")) {
            let value = arg_str
                .and_then(|s| s.strip_prefix("--sort="))
                .map(str::to_owned)
                .or_else(|| args.next().and_then(|v| v.into_string().ok()))
                .unwrap_or_default();
            sort_by_size = match value.as_str() {
                "size" => true,
                "path" => false,
                other => {
                    eprintln!("ERROR: --sort expects 'size' or 'path', got '{other}'");
                    std::process::exit(2);
                }
            };
        } else if arg_str.is_some_and(|s| s.starts_with('-')) || path.is_some() {
            eprintln!("Usage: npkl [path] [--sort size|path] [--]");
            std::process::exit(2);
        } else {
            path = Some(PathBuf::from(arg));
        }
    }
    let path = path.unwrap_or_else(|| PathBuf::from("."));
    if !path.is_dir() {
        eprintln!("ERROR: '{}' is not a directory", path.display());
        std::process::exit(2);
    }

    // Fast scan: find all node_modules without calculating sizes
    let (paths, scan_errors) = libs::scan::find_node_modules(&path);
    if scan_errors > 0 {
        eprintln!("note: {scan_errors} scan error(s), e.g. permission denied");
    }

    if paths.is_empty() {
        println!("No node_modules found.");
        return Ok(());
    }

    // Calculate sizes with a progress bar
    let pb = ProgressBar::new(paths.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("{spinner:.green} [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("#>-"),
    );

    let mut node_items = vec![];
    let mut size_errors = 0usize;
    for path in &paths {
        pb.set_message(path.display().to_string());
        let (size, errors) = get_path_size(path);
        size_errors += errors;
        node_items.push(NodeItem {
            path: path.clone(),
            size,
        });
        pb.inc(1);
    }
    pb.finish_and_clear();

    if size_errors > 0 {
        eprintln!("note: {size_errors} size error(s), some sizes may be understated");
    }

    println!("Total elements:\n{}\n", node_items.len());

    if sort_by_size {
        node_items.sort_by_key(|item| std::cmp::Reverse(item.size));
    } else {
        node_items.sort_by_key(|item| item.path.clone());
    }

    let term = Term::stderr();
    if !term.is_term() {
        // dialoguer would fail with an opaque IO error further down.
        eprintln!("ERROR: npkl requires an interactive terminal");
        std::process::exit(2);
    }

    let selection_result = MultiSelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Select with CURSORS and SPACE. Press ENTER to delete\n")
        .items(&node_items)
        .report(false)
        .clear(true)
        .interact_on_opt(&term);

    match selection_result {
        Ok(Some(positions)) => {
            println!("Selected items:");
            let selected: Vec<_> = positions.iter().map(|i| &node_items[*i]).collect();
            for item in &selected {
                println!("{item}");
            }
            let (deleted, errors) = delete_node_modules(selected);
            println!("Deleted {deleted} of {}.", positions.len());
            for (path, err) in &errors {
                eprintln!("ERROR: could not delete {}: {err}", path.display());
            }
            if !errors.is_empty() {
                std::process::exit(1);
            }
        }
        Ok(None) => println!("User exited using Esc or q"),
        Err(dialoguer_error) => {
            eprintln!("Dialoguer error: {dialoguer_error}");
            return Err(std::io::Error::other(dialoguer_error.to_string()));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_continues_past_failures() {
        let root = std::env::temp_dir().join("npkl_delete_test");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        let missing = root.join("does_not_exist");

        let items = [
            NodeItem {
                path: root.join("a"),
                size: 0,
            },
            NodeItem {
                path: missing.clone(),
                size: 0,
            },
            NodeItem {
                path: root.join("b"),
                size: 0,
            },
        ];
        let (deleted, errors) = delete_node_modules(items.iter());

        // Both real directories are removed even though the middle one fails.
        assert_eq!(deleted, 2);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, missing);
        assert!(!root.join("a").exists());
        assert!(!root.join("b").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
