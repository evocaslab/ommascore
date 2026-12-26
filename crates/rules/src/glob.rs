//! Path patterns: `*` matches within one folder, `**` across folders.

/// Wildcard matching that only ever goes back to the last star, so its time is bounded by
/// `pattern.len() * text.len()`.
fn wildcard<P, T>(
    pattern: &[P],
    text: &[T],
    star: impl Fn(&P) -> bool,
    same: impl Fn(&P, &T) -> bool,
) -> bool {
    let (mut p, mut t) = (0, 0);
    // Where to go on from when the rest of the pattern fails: after the last star, one item later.
    let mut retry = None;
    while let Some(item) = text.get(t) {
        match pattern.get(p) {
            Some(want) if star(want) => {
                p += 1;
                retry = Some((p, t));
            }
            Some(want) if same(want, item) => {
                p += 1;
                t += 1;
            }
            _ => {
                let Some((after, taken)) = retry else {
                    return false;
                };
                (p, t) = (after, taken + 1);
                retry = Some((after, taken + 1));
            }
        }
    }
    pattern.get(p..).is_some_and(|rest| rest.iter().all(star))
}

fn segment(pattern: &str, name: &str) -> bool {
    wildcard(
        pattern.as_bytes(),
        name.as_bytes(),
        |c| *c == b'*',
        |c, t| c == t,
    )
}

/// True when `path` matches `pattern`; a leading `./` is ignored on both.
pub(crate) fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.trim_start_matches("./").split('/').collect();
    let path: Vec<&str> = path.trim_start_matches("./").split('/').collect();
    wildcard(
        &pattern,
        &path,
        |part| *part == "**",
        |part, name| segment(part, name),
    )
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn one_star_stays_in_a_folder_and_two_cross_them() {
        assert!(matches("Dockerfile", "./Dockerfile"));
        assert!(matches("docker/*", "docker/Dockerfile"));
        assert!(!matches("docker/*", "docker/a/Dockerfile"));
        assert!(matches("docker/**", "docker/a/Dockerfile"));
        assert!(matches("**/Dockerfile*", "a/b/Dockerfile.dev"));
        assert!(matches("**/Dockerfile", "Dockerfile"));
        assert!(!matches("*.Dockerfile", "a/x.Dockerfile"));
        assert!(matches("**", "."));
    }

    #[test]
    fn many_wildcards_do_not_take_exponential_time() {
        let started = std::time::Instant::now();
        assert!(!matches("*a*a*a*a*a*a*a*a*b", &"a".repeat(40)));
        let deep = "a/".repeat(40);
        assert!(!matches("**/a/**/a/**/a/**/a/**/a/**/a/**/a/b", &deep));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }
}
