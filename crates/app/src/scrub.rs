use std::path::Path;

const ERROR_CHARS: usize = 500;

pub fn home(text: &str) -> String {
    match dirs::home_dir() {
        Some(dir) => home_in(text, &dir),
        None => text.to_string(),
    }
}

pub fn error(text: &str) -> String {
    cap(&home(text), ERROR_CHARS)
}

pub fn home_in(text: &str, home: &Path) -> String {
    let home = home.to_string_lossy();
    let home = home.trim_end_matches('/');
    if home.is_empty() {
        return text.to_string();
    }
    let mut scrubbed = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(home) {
        let after = &rest[at + home.len()..];
        let whole = after.chars().next().is_none_or(|next| {
            !next.is_alphanumeric() && next != '_' && next != '-' && next != '.'
        });
        scrubbed.push_str(&rest[..at]);
        scrubbed.push_str(if whole { "~" } else { home });
        rest = after;
    }
    scrubbed.push_str(rest);
    scrubbed
}

pub fn cap(text: &str, chars: usize) -> String {
    match text.char_indices().nth(chars) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_directory_becomes_a_tilde_wherever_it_appears() {
        let home = Path::new("/Users/sam");
        assert_eq!(
            home_in("can't read /Users/sam/work/a.yaml or /Users/sam", home),
            "can't read ~/work/a.yaml or ~"
        );
        assert_eq!(home_in("/Users/samantha/x", home), "/Users/samantha/x");
        assert_eq!(home_in("nothing here", home), "nothing here");
    }

    #[test]
    fn errors_are_capped_on_a_character_boundary() {
        let long = "é".repeat(600);
        let capped = cap(&long, ERROR_CHARS);
        assert_eq!(capped.chars().count(), ERROR_CHARS + 1);
        assert!(capped.ends_with('…'));
        assert_eq!(cap("short", ERROR_CHARS), "short");
    }
}
