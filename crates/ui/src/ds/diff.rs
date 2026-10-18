use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Same,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Line(Change, String),
    Gap(usize),
}

pub fn lines(before: &str, after: &str) -> Vec<(Change, String)> {
    let old: Vec<&str> = before.lines().collect();
    let new: Vec<&str> = after.lines().collect();
    let mut longest = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            longest[i][j] = if old[i] == new[j] {
                longest[i + 1][j + 1] + 1
            } else {
                longest[i + 1][j].max(longest[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            out.push((Change::Same, old[i].to_string()));
            i += 1;
            j += 1;
        } else if i < old.len() && (j == new.len() || longest[i + 1][j] >= longest[i][j + 1]) {
            out.push((Change::Removed, old[i].to_string()));
            i += 1;
        } else {
            out.push((Change::Added, new[j].to_string()));
            j += 1;
        }
    }
    out
}

pub fn rows(before: &str, after: &str, context: usize) -> Vec<Row> {
    let all = lines(before, after);
    let near = |at: usize| {
        let from = at.saturating_sub(context);
        let to = (at + context + 1).min(all.len());
        all[from..to]
            .iter()
            .any(|(change, _)| *change != Change::Same)
    };
    let mut out = Vec::new();
    let mut hidden = 0;
    for (at, (change, text)) in all.iter().enumerate() {
        if *change == Change::Same && !near(at) {
            hidden += 1;
            continue;
        }
        if hidden > 0 {
            out.push(Row::Gap(hidden));
            hidden = 0;
        }
        out.push(Row::Line(*change, text.clone()));
    }
    if hidden > 0 && !out.is_empty() {
        out.push(Row::Gap(hidden));
    }
    out
}

#[component]
pub fn Diff(
    #[prop(into)] before: String,
    #[prop(into)] after: String,
    #[prop(optional, into)] label: Option<String>,
) -> impl IntoView {
    let shown = rows(&before, &after, 2);
    let named = label.clone().unwrap_or_else(|| "Changes".to_string());
    view! {
        <div class="ds-diff" role="group" aria-label=named>
            {label.map(|label| view! { <span class="ds-diff-label">{label}</span> })}
            <div class="ds-diff-lines">
                {shown.into_iter().map(|row| match row {
                    Row::Gap(count) => view! {
                        <span class="ds-diff-gap">{format!("\u{22ef} {count} unchanged {}", if count == 1 { "line" } else { "lines" })}</span>
                    }
                    .into_any(),
                    Row::Line(change, text) => {
                        let (class, mark, said) = match change {
                            Change::Same => ("ds-diff-line", " ", "unchanged"),
                            Change::Removed => ("ds-diff-line removed", "\u{2212}", "removed"),
                            Change::Added => ("ds-diff-line added", "+", "added"),
                        };
                        view! {
                            <span class=class>
                                <span class="ds-diff-mark" aria-label=said>{mark}</span>
                                <span class="ds-diff-text">{text}</span>
                            </span>
                        }
                        .into_any()
                    }
                }).collect_view()}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_line_shows_as_removed_then_added() {
        let before = "a\nb\nc\n";
        let after = "a\nB\nc\nd\n";
        assert_eq!(
            lines(before, after),
            vec![
                (Change::Same, "a".to_string()),
                (Change::Removed, "b".to_string()),
                (Change::Added, "B".to_string()),
                (Change::Same, "c".to_string()),
                (Change::Added, "d".to_string()),
            ]
        );
    }

    #[test]
    fn unchanged_runs_far_from_a_change_fold_into_gaps() {
        let before: String = (1..=20).map(|n| format!("line {n}\n")).collect();
        let after = before.replace("line 10\n", "line ten\n");
        let shown = rows(&before, &after, 2);
        assert_eq!(shown.first(), Some(&Row::Gap(7)));
        assert_eq!(shown.last(), Some(&Row::Gap(8)));
        assert!(shown.contains(&Row::Line(Change::Removed, "line 10".into())));
        assert!(shown.contains(&Row::Line(Change::Added, "line ten".into())));
        assert_eq!(rows("same\n", "same\n", 2), Vec::new());
    }
}
