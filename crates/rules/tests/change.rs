//! The diff and the atomic write of a fixed file.

use std::fs;

use ommascore_rules::Change;

fn change(old: &str, new: &str) -> Change {
    Change {
        old: old.to_owned(),
        new: new.to_owned(),
    }
}

#[test]
fn the_diff_shows_changed_added_and_removed_lines() {
    let change = change("a\nb\nc\nd\ne\nf\n", "a\nb\nc\nd\nE\nnew\nf");
    assert_eq!(
        change.diff("x.txt"),
        "\
--- x.txt
+++ x.txt
@@ -2,5 +2,6 @@
 b
 c
 d
-e
-f
+E
+new
+f
\\ No newline at end of file
"
    );
}

#[test]
fn no_change_has_no_diff() {
    assert_eq!(change("a\n", "a\n").diff("x.txt"), "");
}

#[test]
fn a_write_replaces_the_file_and_leaves_nothing_beside_it() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("x.txt");
    fs::write(&path, "old\n").unwrap();
    change("old\n", "new\n").write(&path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_file_that_changed_since_it_was_read_is_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("x.txt");
    fs::write(&path, "edited meanwhile\n").unwrap();
    let error = change("old\n", "new\n").write(&path).unwrap_err();
    assert!(error.to_string().contains("changed since"), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "edited meanwhile\n");
}

#[cfg(unix)]
#[test]
fn the_mode_and_a_symlink_stay_and_a_read_only_file_is_refused() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("x.txt");
    let link = folder.path().join("link.txt");
    fs::write(&path, "old\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o750)).unwrap();
    symlink(&path, &link).unwrap();
    change("old\n", "new\n").write(&link).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    let mode = fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o750);

    fs::set_permissions(&path, fs::Permissions::from_mode(0o440)).unwrap();
    let error = change("new\n", "newer\n").write(&path).unwrap_err();
    assert!(error.to_string().contains("read-only"), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
}
