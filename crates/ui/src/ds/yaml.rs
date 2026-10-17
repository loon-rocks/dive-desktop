use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Key,
    Str,
    Template,
    Comment,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn push(out: &mut Vec<(Tok, String)>, tok: Tok, text: &str) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some((last, existing)) if *last == tok => existing.push_str(text),
        _ => out.push((tok, text.to_string())),
    }
}

fn templated(out: &mut Vec<(Tok, String)>, base: Tok, text: &str) {
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        push(out, base, &rest[..open]);
        match rest[open..].find("}}") {
            Some(close) => {
                push(out, Tok::Template, &rest[open..open + close + 2]);
                rest = &rest[open + close + 2..];
            }
            None => {
                push(out, base, &rest[open..]);
                rest = "";
            }
        }
    }
    push(out, base, rest);
}

fn key_len(text: &str) -> Option<usize> {
    let end = text.find(':')?;
    let key = &text[..end];
    let valid = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.');
    let after = text[end + 1..].chars().next();
    (valid && after.is_none_or(|c| c == ' ')).then_some(end)
}

fn value(out: &mut Vec<(Tok, String)>, text: &str) {
    let mut rest = text;
    while !rest.is_empty() {
        let first = rest.chars().next().unwrap_or(' ');
        if matches!(first, ' ' | '{' | '}' | ',' | '[' | ']') {
            push(out, Tok::Plain, &rest[..1]);
            rest = &rest[1..];
        } else if (first == '"' || first == '\'')
            && out
                .last()
                .is_none_or(|(_, t)| t.ends_with([' ', '{', '[', ',']))
        {
            let close = rest[1..].find(first).map(|i| i + 2).unwrap_or(rest.len());
            templated(out, Tok::Str, &rest[..close]);
            rest = &rest[close..];
        } else if first == '#' && out.last().is_none_or(|(_, t)| t.ends_with(' ')) {
            push(out, Tok::Comment, rest);
            rest = "";
        } else if let Some(len) =
            key_len(rest).filter(|_| out.last().is_none_or(|(_, t)| t.ends_with(['{', ',', ' '])))
        {
            push(out, Tok::Key, &rest[..len]);
            rest = &rest[len..];
        } else {
            let stop = rest
                .char_indices()
                .skip(1)
                .find(|(_, c)| matches!(c, ' ' | '{' | '}' | ',' | '[' | ']'))
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            templated(out, Tok::Plain, &rest[..stop]);
            rest = &rest[stop..];
        }
    }
}

fn block_start(text: &str) -> bool {
    let trimmed = text.trim_end();
    let marker = trimmed.rsplit(": ").next().unwrap_or("");
    trimmed.contains(": ") && matches!(marker, "|" | ">" | "|-" | ">-" | "|+" | ">+")
}

pub fn highlight(yaml: &str) -> Vec<Vec<(Tok, String)>> {
    let mut block: Option<usize> = None;
    yaml.lines()
        .map(|line| {
            let mut out = Vec::new();
            let depth = indent(line);
            if let Some(owner) = block {
                if line.trim().is_empty() || depth > owner {
                    templated(&mut out, Tok::Plain, line);
                    return out;
                }
                block = None;
            }
            if line.trim_start().starts_with('#') {
                push(&mut out, Tok::Comment, line);
                return out;
            }
            push(&mut out, Tok::Plain, &line[..depth]);
            let mut rest = &line[depth..];
            if let Some(after) = rest.strip_prefix("- ") {
                push(&mut out, Tok::Plain, "- ");
                rest = after;
            }
            if let Some(len) = key_len(rest) {
                push(&mut out, Tok::Key, &rest[..len]);
                push(&mut out, Tok::Plain, ":");
                rest = &rest[len + 1..];
            }
            value(&mut out, rest);
            if block_start(line) {
                block = Some(depth);
            }
            out
        })
        .collect()
}

pub fn code(tokens: Vec<(Tok, String)>) -> impl IntoView {
    let mut tokens = tokens;
    let mut depth = 0;
    if let Some((Tok::Plain, text)) = tokens.first_mut() {
        let trimmed = text.trim_start().to_string();
        depth = text.len() - trimmed.len();
        *text = trimmed;
    }
    view! {
        <span class="y-code" style=format!("--indent: {depth}ch")>
            {tokens.into_iter().map(|(tok, text)| match tok {
                Tok::Plain => view! { <span>{text}</span> }.into_any(),
                Tok::Key => view! { <span class="y-key">{text}</span> }.into_any(),
                Tok::Str => view! { <span class="y-str">{text}</span> }.into_any(),
                Tok::Template => view! { <span class="y-tpl">{text}</span> }.into_any(),
                Tok::Comment => view! { <span class="y-com">{text}</span> }.into_any(),
            }).collect_view()}
        </span>
    }
}

#[component]
pub fn Yaml(
    #[prop(into)] text: String,
    #[prop(optional, into)] label: Option<String>,
    #[prop(default = true)] numbered: bool,
) -> impl IntoView {
    view! {
        <pre class="yaml-view" class:unnumbered=!numbered aria-label=label>
            {highlight(&text).into_iter().enumerate().map(|(index, tokens)| view! {
                <span class="yaml-line">
                    {numbered.then(|| view! { <span class="yaml-no" aria-hidden="true">{index + 1}</span> })}
                    {code(tokens)}
                </span>
            }).collect_view()}
        </pre>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: &str = "# header\nversion: 1\nidentifier: demo\nsteps:\n  - id: E0\n    tool_name: github__tool__git_diff\n    input:\n      base: \"{{input.base}}\"\n\n  - tool_name: exit\n    id: E1\n    input:\n      infer: |\n        - not: a key\n        still prose\n    reasoning: skip\nfinish: output\n";

    #[test]
    fn keys_strings_and_templates_get_their_own_tokens() {
        let lines = highlight(PLAN);
        assert_eq!(lines[0], vec![(Tok::Comment, "# header".to_string())]);
        assert_eq!(
            lines[7],
            vec![
                (Tok::Plain, "      ".into()),
                (Tok::Key, "base".into()),
                (Tok::Plain, ": ".into()),
                (Tok::Str, "\"".into()),
                (Tok::Template, "{{input.base}}".into()),
                (Tok::Str, "\"".into()),
            ]
        );
        assert_eq!(
            lines[13],
            vec![(Tok::Plain, "        - not: a key".to_string())]
        );
        assert_eq!(lines[15][1], (Tok::Key, "reasoning".to_string()));
    }

    #[test]
    fn apostrophes_inside_plain_text_are_not_strings() {
        let lines = highlight("description: The author's title\n");
        assert!(lines[0].iter().all(|(t, _)| *t != Tok::Str));
    }

    #[test]
    fn flow_mappings_colour_their_keys() {
        let lines = highlight("when: { value: \"{{E0.text}}\", op: empty }\n");
        let keys: Vec<&str> = lines[0]
            .iter()
            .filter(|(t, _)| *t == Tok::Key)
            .map(|(_, s)| s.as_str())
            .collect();
        assert_eq!(keys, ["when", "value", "op"]);
    }
}
