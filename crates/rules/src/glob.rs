//! Path patterns: `*` matches within one folder, `**` across folders.

fn segment(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => {
            (0..=text.len()).any(|at| segment(rest, text.get(at..).unwrap_or_default()))
        }
        Some((c, rest)) => text
            .split_first()
            .is_some_and(|(t, more)| t == c && segment(rest, more)),
    }
}

fn parts(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => {
            (0..=path.len()).any(|at| parts(rest, path.get(at..).unwrap_or_default()))
        }
        Some((first, rest)) => path.split_first().is_some_and(|(head, tail)| {
            segment(first.as_bytes(), head.as_bytes()) && parts(rest, tail)
        }),
    }
}

/// True when `path` matches `pattern`; a leading `./` is ignored on both.
pub(crate) fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.trim_start_matches("./").split('/').collect();
    let path: Vec<&str> = path.trim_start_matches("./").split('/').collect();
    parts(&pattern, &path)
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
