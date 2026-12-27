pub const GITHUB_REPO: &str = "TRESOP-Cloud/Kronos-Depots";

pub fn repo_of(address: &str) -> Option<String> {
    let t = address.trim().trim_end_matches('/');
    let t = t.strip_prefix("https://").unwrap_or(t);
    let t = t.strip_prefix("github.com/").unwrap_or(t);
    let t = t.strip_suffix(".git").unwrap_or(t);
    let good = |p: &str| !p.is_empty() && !p.starts_with('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let (owner, name) = t.split_once('/')?;
    (good(owner) && good(name)).then(|| format!("{owner}/{name}"))
}

fn numbers(tag: &str) -> Option<Vec<u64>> {
    let t = tag.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let end = t.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(t.len());
    let mut v = t[..end].trim_end_matches('.').split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u64>>>()?;
    while v.last() == Some(&0) {
        v.pop();
    }
    Some(v)
}

pub fn newer(tag: &str, mine: &str) -> Option<String> {
    let (theirs, mine) = (numbers(tag)?, numbers(mine)?);
    (theirs > mine && tag.len() < 30).then(|| tag.trim().trim_start_matches(|c: char| !c.is_ascii_digit()).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_addresses() {
        for (tag, want) in [("v1.0.1", Some("1.0.1")), ("1.1", Some("1.1")), ("v2", Some("2")), ("Release 1.10", Some("1.10")), ("v1.0", None), ("1.0.0", None), ("0.9.9", None), ("latest", None), ("", None), ("1..2", None)] {
            assert_eq!(newer(tag, "1.0.0").as_deref(), want, "{tag}");
        }
        for a in ["me/kronos-installer", "https://github.com/me/kronos-installer/", "github.com/me/kronos-installer.git"] {
            assert_eq!(repo_of(a).as_deref(), Some("me/kronos-installer"));
        }
        for a in ["", "me", "https://example.com/me/x", "me/x/y", "me/x?y=1", "../x"] {
            assert_eq!(repo_of(a), None, "{a}");
        }
        assert!(GITHUB_REPO.is_empty() || repo_of(GITHUB_REPO).is_some());
    }
}
