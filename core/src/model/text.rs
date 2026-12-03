//! Rules for user-typed text: tags, file-name slugs, and headings inside descriptions and comments.

/// Slugs in file names are cut at this many characters.
const MAX_SLUG_LEN: usize = 40;

/// Splits on commas/whitespace, drops a leading `#`, lowercases and dedupes.
pub fn parse_tags(s: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for raw in s.split(|c: char| c == ',' || c.is_whitespace()) {
        let tag = raw.trim_start_matches('#').to_lowercase();
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// People's names as typed: splits on commas, whitespace and parentheses (which a file's lines could not hold in a
/// name), drops a leading `@`, and leaves out a name already there, whatever the case of either; each keeps its case.
pub fn parse_names(s: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for raw in s.split(|c: char| c == ',' || c == '(' || c == ')' || c.is_whitespace()) {
        let name = raw.strip_prefix('@').unwrap_or(raw);
        if !name.is_empty() && !names.iter().any(|n| same_name(n, name)) {
            names.push(name.to_string());
        }
    }
    names
}

/// The one name `s` is, as [`parse_names`] reads it; `None` for none or several.
pub fn one_name(s: &str) -> Option<String> {
    let mut names = parse_names(s).into_iter();
    names.next().filter(|_| names.next().is_none())
}

/// Whether two names are the same person: names are compared whatever their case.
pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Unwraps what writing into a `String` returned: `fmt::Write` for `String` never fails, so an error could only come
/// from a `Display` that breaks its contract, a bug.
pub(crate) fn infallible(written: std::fmt::Result) {
    written.expect("writing to a String cannot fail");
}

/// `1 session`, `3 sessions`: `n` with its noun, `one` for one and `many` otherwise (`0 sessions`).
pub fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A title on one line, as its file's `# ` line holds it: line breaks typed into it (`kb add $'Plan\nSteps'`) become
/// spaces, rather than lines the file would read as something else, and the ends are trimmed.
pub fn one_line(title: &str) -> String {
    // A lone `\r` is a line break too, as markdown reads it, though `str::lines` keeps it.
    title.split(['\n', '\r']).map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `Fix: prod login!` → `fix-prod-login`; ASCII only so the name works on every file system.
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.chars() {
        if slug.len() >= MAX_SLUG_LEN {
            break;
        }
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() { "task".to_string() } else { slug.to_string() }
}

/// In a task file `## ` starts a section and, inside Comments, `### ` starts a comment.
/// Headings typed into a description or comment are pushed below those levels so they
/// can't break the file. Returns the text and whether anything was changed.
pub fn sanitize_description(text: &str) -> (String, bool) {
    demote(text, &["## "], "### ")
}

/// See [`sanitize_description`].
pub fn sanitize_comment(text: &str) -> (String, bool) {
    demote(text, &["## ", "### "], "#### ")
}

/// Rewrites lines starting with any of `prefixes` to start with `to` instead.
fn demote(text: &str, prefixes: &[&str], to: &str) -> (String, bool) {
    let mut changed = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| match prefixes.iter().find_map(|p| line.strip_prefix(p)) {
            Some(rest) => {
                changed = true;
                format!("{to}{rest}")
            }
            None => line.to_string(),
        })
        .collect();
    (lines.join("\n").trim().to_string(), changed)
}

/// A readable name for the page a task waits on, from its URL: `PR #12` for a pull request (`/pull/12`, `/pulls/12`,
/// `/pull-requests/12`), `MR !12` for a GitLab merge request, `issue #12` for an issue; any other URL as it is.
pub fn wait_label(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let mut parts = path.trim_end_matches('/').rsplit('/');
    let (Some(number), Some(kind)) = (parts.next(), parts.next()) else { return url.to_string() };
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return url.to_string();
    }
    match kind {
        "pull" | "pulls" | "pull-requests" => format!("PR #{number}"),
        "merge_requests" => format!("MR !{number}"),
        "issues" => format!("issue #{number}"),
        _ => url.to_string(),
    }
}

/// `[PR #12](URL)`: what a task waits on, as a markdown link.
pub fn wait_link(url: &str) -> String {
    format!("[{}]({url})", wait_label(url))
}

/// Checks that `url` can be what a task waits on: an `http(s)` address with no whitespace or parentheses, which
/// would break the markdown link it's shown as.
pub fn check_wait_url(url: &str) -> Result<(), String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    if rest.is_none_or(str::is_empty) || url.contains(|c: char| c.is_whitespace() || c == '(' || c == ')') {
        return Err(format!("`{url}` isn't an http(s) URL without spaces or parentheses"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model/text.rs"]
mod tests;
