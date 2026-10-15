use loon_dive_ipc::StepItem;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub id: String,
    pub first: usize,
    pub last: usize,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_blank(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_string()
}

fn item_id(lines: &[&str], start: usize, end: usize, key_indent: usize) -> Option<String> {
    (start..=end).find_map(|index| {
        let line = lines[index];
        let body = if index == start {
            line.trim_start().strip_prefix("- ")?.trim_start()
        } else if indent(line) == key_indent {
            line.trim_start()
        } else {
            return None;
        };
        body.strip_prefix("id:").map(unquote)
    })
}

const BODIES: [&str; 3] = ["do", "then", "else"];

fn is_dash(line: &str) -> bool {
    line.trim_start().starts_with("- ") || line.trim() == "-"
}

fn items(lines: &[&str], from: usize, end: usize) -> (Vec<(usize, usize)>, usize) {
    let mut starts = Vec::new();
    let mut item_indent = None;
    let mut stop = end;
    for (index, line) in lines.iter().enumerate().take(end).skip(from) {
        if is_blank(line) {
            continue;
        }
        let depth = indent(line);
        let dash = is_dash(line);
        match item_indent {
            None if dash => {
                item_indent = Some(depth);
                starts.push(index);
            }
            None => {
                stop = index;
                break;
            }
            Some(at) if dash && depth == at => starts.push(index),
            Some(at) if depth < at || (depth == at && !dash) => {
                stop = index;
                break;
            }
            _ => {}
        }
    }
    let spans = starts
        .iter()
        .enumerate()
        .map(|(n, &start)| {
            let mut last = starts.get(n + 1).copied().unwrap_or(stop) - 1;
            while last > start && is_blank(lines[last]) {
                last -= 1;
            }
            (start, last)
        })
        .collect();
    (spans, item_indent.unwrap_or(0))
}

fn block_last(lines: &[&str], key: usize, end: usize) -> usize {
    let at = indent(lines[key]);
    let mut last = key;
    for (index, line) in lines.iter().enumerate().take(end).skip(key + 1) {
        if is_blank(line) {
            continue;
        }
        let depth = indent(line);
        if depth < at || (depth == at && !is_dash(line)) {
            break;
        }
        last = index;
    }
    last
}

fn body_spans(
    lines: &[&str],
    key: usize,
    last: usize,
    name: &str,
    owner: &str,
    out: &mut Vec<Span>,
) {
    let Some(first) = (key + 1..=last).find(|&i| !is_blank(lines[i])) else {
        return;
    };
    if is_dash(lines[first]) {
        let (list, at) = items(lines, key + 1, last + 1);
        for (n, (start, end)) in list.into_iter().enumerate() {
            let id = item_id(lines, start, end, at + 2)
                .unwrap_or_else(|| format!("{owner}.{name}[{n}]"));
            out.push(Span {
                id: id.clone(),
                first: start + 1,
                last: end + 1,
            });
            nested_spans(lines, start, end, at + 2, &id, out);
        }
    } else {
        let id = format!("{owner}.{name}");
        out.push(Span {
            id: id.clone(),
            first: key + 1,
            last: last + 1,
        });
        nested_spans(lines, first, last, indent(lines[first]), &id, out);
    }
}

fn nested_spans(
    lines: &[&str],
    start: usize,
    last: usize,
    key_indent: usize,
    owner: &str,
    out: &mut Vec<Span>,
) {
    let Some(input) = (start..=last).find(|&i| {
        let line = lines[i];
        let body = line.trim_start();
        let body = if i == start {
            body.strip_prefix("- ").unwrap_or(body)
        } else if indent(line) == key_indent {
            body
        } else {
            return false;
        };
        body.trim_end() == "input:"
    }) else {
        return;
    };
    let input_last = block_last(lines, input, last + 1);
    let Some(child) = (input + 1..=input_last)
        .find(|&i| !is_blank(lines[i]))
        .map(|i| indent(lines[i]))
    else {
        return;
    };
    for index in input + 1..=input_last {
        let line = lines[index];
        if is_blank(line) || indent(line) != child {
            continue;
        }
        let Some(name) = line.trim().strip_suffix(':') else {
            continue;
        };
        if name == "cases" {
            let cases_last = block_last(lines, index, input_last + 1);
            let Some(at) = (index + 1..=cases_last)
                .find(|&i| !is_blank(lines[i]))
                .map(|i| indent(lines[i]))
            else {
                continue;
            };
            for case in index + 1..=cases_last {
                let line = lines[case];
                if is_blank(line) || indent(line) != at {
                    continue;
                }
                if let Some(name) = line.trim().strip_suffix(':') {
                    let end = block_last(lines, case, cases_last + 1);
                    body_spans(lines, case, end, name, owner, out);
                }
            }
        } else if BODIES.contains(&name) {
            let end = block_last(lines, index, input_last + 1);
            body_spans(lines, index, end, name, owner, out);
        }
    }
}

pub fn step_spans(yaml: &str) -> Vec<Span> {
    let lines: Vec<&str> = yaml.lines().collect();
    let Some(head) = lines
        .iter()
        .position(|line| indent(line) == 0 && line.trim_end() == "steps:")
    else {
        return Vec::new();
    };
    let (list, at) = items(&lines, head + 1, lines.len());
    let mut out = Vec::new();
    for (start, last) in list {
        let Some(id) = item_id(&lines, start, last, at + 2) else {
            continue;
        };
        out.push(Span {
            id: id.clone(),
            first: start + 1,
            last: last + 1,
        });
        nested_spans(&lines, start, last, at + 2, &id, &mut out);
    }
    out
}

pub fn owner(spans: &[Span], line: usize) -> Option<&Span> {
    spans
        .iter()
        .filter(|s| (s.first..=s.last).contains(&line))
        .min_by_key(|s| s.last - s.first)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Body {
        depth: usize,
        label: String,
    },
    Step {
        depth: usize,
        key: String,
        label: Option<String>,
        step: StepItem,
    },
}

struct Body {
    name: String,
    single: bool,
    steps: Vec<(String, StepItem)>,
}

fn body_item(value: &Value) -> Option<StepItem> {
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    value.get("tool_name")?.as_str()?;
    Some(StepItem {
        id: text("id"),
        tool: text("tool_name"),
        reasoning: text("reasoning"),
        input: value.get("input").cloned().unwrap_or(Value::Null),
    })
}

fn bodies(step: &StepItem, key: &str) -> Vec<Body> {
    if !is_control(&step.tool) {
        return Vec::new();
    }
    let mut found: Vec<(String, &Value)> = BODIES
        .iter()
        .filter_map(|name| step.input.get(*name).map(|v| (name.to_string(), v)))
        .collect();
    if let Some(Value::Object(cases)) = step.input.get("cases") {
        found.extend(cases.iter().map(|(name, v)| (name.clone(), v)));
    }
    found
        .into_iter()
        .filter_map(|(name, value)| match value {
            Value::Array(list) => Some(Body {
                steps: list
                    .iter()
                    .enumerate()
                    .filter_map(|(n, v)| {
                        let item = body_item(v)?;
                        let key = if item.id.is_empty() {
                            format!("{key}.{name}[{n}]")
                        } else {
                            item.id.clone()
                        };
                        Some((key, item))
                    })
                    .collect(),
                single: false,
                name,
            }),
            other => body_item(other).map(|item| Body {
                steps: vec![(format!("{key}.{name}"), item)],
                single: true,
                name,
            }),
        })
        .collect()
}

fn walk(step: &StepItem, key: String, label: Option<String>, depth: usize, out: &mut Vec<Entry>) {
    let children = bodies(step, &key);
    out.push(Entry::Step {
        depth,
        key,
        label,
        step: step.clone(),
    });
    for body in children {
        if !body.single {
            out.push(Entry::Body {
                depth: depth + 1,
                label: body.name.clone(),
            });
        }
        for (key, child) in body.steps {
            let label = child.id.is_empty().then(|| body.name.clone());
            walk(&child, key, label, depth + 1, out);
        }
    }
}

pub fn tree(steps: &[StepItem]) -> Vec<Entry> {
    let mut out = Vec::new();
    for step in steps {
        walk(step, step.id.clone(), None, 0, &mut out);
    }
    out
}

fn find_in(group: &[(String, StepItem)], key: &str) -> Option<(Vec<StepItem>, usize)> {
    if let Some(index) = group.iter().position(|(k, _)| k == key) {
        let steps = group
            .iter()
            .map(|(k, s)| StepItem {
                id: k.clone(),
                ..s.clone()
            })
            .collect();
        return Some((steps, index));
    }
    group.iter().find_map(|(k, step)| {
        bodies(step, k)
            .into_iter()
            .find_map(|body| find_in(&body.steps, key))
    })
}

pub fn find(steps: &[StepItem], key: &str) -> Option<(Vec<StepItem>, usize)> {
    let group: Vec<(String, StepItem)> = steps.iter().map(|s| (s.id.clone(), s.clone())).collect();
    find_in(&group, key)
}

pub fn top_span(yaml: &str, keys: &[&str], id: &str) -> Option<Span> {
    let lines: Vec<&str> = yaml.lines().collect();
    let start = lines.iter().position(|line| {
        indent(line) == 0
            && keys.iter().any(|key| {
                line.trim_end() == format!("{key}:") || line.starts_with(&format!("{key}: "))
            })
    })?;
    let mut last = start;
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if is_blank(line) {
            continue;
        }
        if indent(line) == 0 {
            break;
        }
        last = index;
    }
    Some(Span {
        id: id.to_string(),
        first: start + 1,
        last: last + 1,
    })
}

pub fn is_control(tool: &str) -> bool {
    matches!(
        tool,
        "exit" | "route" | "filter" | "map" | "reduce" | "ask" | "plan_and_execute"
    )
}

pub fn gate(step: &StepItem) -> Option<&'static str> {
    if !matches!(step.tool.as_str(), "exit" | "route" | "filter") {
        return None;
    }
    let has = |key: &str| step.input.get(key).is_some();
    if has("infer") {
        Some("infer")
    } else if has("decide") {
        Some("decide")
    } else {
        Some("gate")
    }
}

pub fn kind(step: &StepItem) -> String {
    let tool = step.tool.as_str();
    match tool {
        "exit" => "Control step \u{b7} exit gate".to_string(),
        "route" => "Control step \u{b7} route".to_string(),
        "filter" => "Control step \u{b7} filter".to_string(),
        "map" => "Control step \u{b7} map".to_string(),
        "reduce" => "Control step \u{b7} reduce".to_string(),
        "ask" => "Control step \u{b7} ask".to_string(),
        "plan_and_execute" => "Control step \u{b7} planner".to_string(),
        _ if tool.starts_with("agent__") => "Agent step".to_string(),
        _ if tool.starts_with("plan__") => "Plan call".to_string(),
        _ => "Tool call".to_string(),
    }
}

fn templates(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let mut rest = text.as_str();
            while let Some(open) = rest.find("{{") {
                let Some(close) = rest[open..].find("}}") else {
                    break;
                };
                let inner = rest[open + 2..open + close].trim().to_string();
                if !inner.is_empty() && !out.contains(&inner) {
                    out.push(inner);
                }
                rest = &rest[open + close + 2..];
            }
        }
        Value::Array(items) => items.iter().for_each(|item| templates(item, out)),
        Value::Object(map) => map.values().for_each(|item| templates(item, out)),
        _ => {}
    }
}

pub fn reads(step: &StepItem) -> Vec<String> {
    let mut out = Vec::new();
    templates(&step.input, &mut out);
    out
}

fn bare(text: &str) -> String {
    let trimmed = text.trim();
    trimmed
        .strip_prefix("{{")
        .and_then(|t| t.strip_suffix("}}"))
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|| trimmed.to_string())
}

fn first_line(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    line.trim().to_string()
}

pub fn condition(step: &StepItem) -> Option<String> {
    let key = match step.tool.as_str() {
        "exit" => "when",
        "route" => "if",
        "filter" => "where",
        _ => return None,
    };
    let input = &step.input;
    if let Some(prompt) = input.get("infer") {
        let text = prompt
            .as_str()
            .map(first_line)
            .or_else(|| prompt.get("prompt").and_then(Value::as_str).map(first_line))
            .unwrap_or_default();
        return Some(format!("infer: {text}"));
    }
    if let Some(decide) = input.get("decide") {
        let text = decide
            .as_str()
            .map(first_line)
            .or_else(|| {
                decide
                    .get("question")
                    .and_then(Value::as_str)
                    .map(first_line)
            })
            .unwrap_or_default();
        return Some(format!("decide: {text}"));
    }
    let when = input.get(key)?;
    let text = |field: &str| when.get(field).map(scalar);
    let mut parts: Vec<String> = Vec::new();
    parts.extend(text("value").map(|v| bare(&v)));
    parts.extend(text("op"));
    parts.extend(text("to").map(|v| bare(&v)));
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

pub fn status(step: &StepItem) -> Option<String> {
    (step.tool == "exit").then(|| {
        step.input
            .get("status")
            .map(scalar)
            .unwrap_or_else(|| "success".to_string())
    })
}

pub fn skips(steps: &[StepItem], index: usize) -> Option<String> {
    let step = steps.get(index)?;
    if step.tool != "exit" {
        return None;
    }
    let later: Vec<&str> = steps[index + 1..].iter().map(|s| s.id.as_str()).collect();
    (!later.is_empty()).then(|| format!("{} when it fires", later.join(", ")))
}

pub fn shape(steps: &[StepItem]) -> String {
    let mut text = match steps.len() {
        1 => "1 step".to_string(),
        n => format!("{n} steps"),
    };
    let named = [
        ("exit", "exit gate"),
        ("route", "route"),
        ("filter", "filter"),
        ("map", "map"),
        ("reduce", "reduce"),
        ("ask", "ask"),
    ];
    for (tool, label) in named {
        let count = steps.iter().filter(|s| s.tool == tool).count();
        match count {
            0 => {}
            1 => text.push_str(&format!(" \u{b7} 1 {label}")),
            n => text.push_str(&format!(" \u{b7} {n} {label}s")),
        }
    }
    text
}

pub fn step_of_ref<'a>(reference: &str, steps: &'a [StepItem]) -> Option<&'a str> {
    let root = reference.split(['.', '[']).next().unwrap_or("");
    steps.iter().find(|s| s.id == root).map(|s| s.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PLAN: &str = "# header\nversion: 1\nidentifier: demo\nsteps:\n  - id: E0\n    tool_name: github__tool__git_diff\n    input:\n      base: \"{{input.base}}\"\n\n  - tool_name: exit\n    id: E1\n    input:\n      infer: |\n        - not: a key\n        still prose\n    reasoning: skip\nfinish: output\n";

    fn step(id: &str, tool: &str, input: Value) -> StepItem {
        StepItem {
            id: id.into(),
            tool: tool.into(),
            reasoning: String::new(),
            input,
        }
    }

    #[test]
    fn top_level_blocks_span_until_the_next_top_level_key() {
        let yaml = "identifier: x\ninput_schema:\n  type: object\n\n  properties: {}\nsteps:\n  - id: E0\noutput:\n  a: '{{E0}}'\n";
        assert_eq!(
            top_span(yaml, &["input_schema"], "@inputs"),
            Some(Span {
                id: "@inputs".into(),
                first: 2,
                last: 5
            })
        );
        assert_eq!(
            top_span(yaml, &["output", "finish"], "@output"),
            Some(Span {
                id: "@output".into(),
                first: 8,
                last: 9
            })
        );
        assert_eq!(top_span(yaml, &["missing"], "@x"), None);
    }

    #[test]
    fn each_step_spans_its_lines_whatever_the_key_order() {
        let spans = step_spans(PLAN);
        assert_eq!(
            spans,
            vec![
                Span {
                    id: "E0".into(),
                    first: 5,
                    last: 8
                },
                Span {
                    id: "E1".into(),
                    first: 10,
                    last: 16
                },
            ]
        );
    }

    const NESTED: &str = "steps:\n- id: notes\n  tool_name: map\n  input:\n    over: '{{c.commits}}'\n    do:\n    - id: files\n      tool_name: git\n      input:\n        base: x\n    - id: kind\n      tool_name: route\n      input:\n        infer: user facing?\n        then:\n        - id: note\n          tool_name: builtin__infer\n          input:\n            instruction: |-\n              - not: a step\n        else:\n          tool_name: builtin__reshape\n          input:\n            shape: {}\n- id: changelog\n  tool_name: reduce\n  input:\n    do:\n      tool_name: builtin__reshape\nfinish: output\n";

    #[test]
    fn steps_inside_bodies_get_their_own_spans() {
        let spans = step_spans(NESTED);
        let found: Vec<(&str, usize, usize)> = spans
            .iter()
            .map(|s| (s.id.as_str(), s.first, s.last))
            .collect();
        assert_eq!(
            found,
            [
                ("notes", 2, 24),
                ("files", 7, 10),
                ("kind", 11, 24),
                ("note", 16, 20),
                ("kind.else", 21, 24),
                ("changelog", 25, 29),
                ("changelog.do", 28, 29),
            ]
        );
        assert_eq!(owner(&spans, 17).map(|s| s.id.as_str()), Some("note"));
        assert_eq!(owner(&spans, 14).map(|s| s.id.as_str()), Some("kind"));
        assert_eq!(owner(&spans, 4).map(|s| s.id.as_str()), Some("notes"));
    }

    #[test]
    fn the_tree_nests_body_steps_under_their_parent() {
        let steps = vec![
            step(
                "notes",
                "map",
                json!({ "do": [
                    { "id": "files", "tool_name": "git" },
                    { "id": "kind", "tool_name": "route", "input": {
                        "then": [{ "id": "note", "tool_name": "builtin__infer" }],
                        "else": { "tool_name": "builtin__reshape" }
                    } }
                ] }),
            ),
            step(
                "plain",
                "git",
                json!({ "do": [{ "id": "x", "tool_name": "y" }] }),
            ),
        ];
        let rows: Vec<String> = tree(&steps)
            .into_iter()
            .map(|entry| match entry {
                Entry::Body { depth, label } => format!("{depth} [{label}]"),
                Entry::Step {
                    depth, key, label, ..
                } => {
                    format!(
                        "{depth} {key}{}",
                        label.map(|l| format!(" ({l})")).unwrap_or_default()
                    )
                }
            })
            .collect();
        assert_eq!(
            rows,
            [
                "0 notes",
                "1 [do]",
                "1 files",
                "1 kind",
                "2 [then]",
                "2 note",
                "2 kind.else (else)",
                "0 plain",
            ]
        );
        let (group, index) = find(&steps, "note").unwrap();
        assert_eq!((group.len(), index, group[0].id.as_str()), (1, 0, "note"));
        let (group, index) = find(&steps, "kind.else").unwrap();
        assert_eq!(
            (group[index].id.as_str(), group[index].tool.as_str()),
            ("kind.else", "builtin__reshape")
        );
        assert_eq!(
            find(&steps, "files").map(|(g, i)| (g.len(), i)),
            Some((2, 0))
        );
        assert_eq!(find(&steps, "missing"), None);
    }

    #[test]
    fn exit_gates_describe_their_condition_and_what_they_skip() {
        let steps = vec![
            step(
                "E0",
                "github__tool__git_diff",
                json!({ "base": "{{input.base}}" }),
            ),
            step(
                "E1",
                "exit",
                json!({ "when": { "value": "{{E0.text}}", "op": "empty" }, "status": "success" }),
            ),
            step("E2", "github__tool__git_diff", json!({})),
            step(
                "E3",
                "exit",
                json!({ "infer": "Does this PR change a schema?\nMore.", "status": "error" }),
            ),
        ];
        assert_eq!(gate(&steps[1]), Some("gate"));
        assert_eq!(gate(&steps[3]), Some("infer"));
        assert_eq!(gate(&steps[0]), None);
        assert_eq!(condition(&steps[1]).as_deref(), Some("E0.text empty"));
        assert_eq!(
            condition(&steps[3]).as_deref(),
            Some("infer: Does this PR change a schema?")
        );
        assert_eq!(status(&steps[3]).as_deref(), Some("error"));
        assert_eq!(skips(&steps, 1).as_deref(), Some("E2, E3 when it fires"));
        assert_eq!(skips(&steps, 3), None);
        assert_eq!(reads(&steps[1]), ["E0.text"]);
        assert_eq!(step_of_ref("E0.text", &steps), Some("E0"));
        assert_eq!(step_of_ref("input.base", &steps), None);
        assert_eq!(shape(&steps), "4 steps \u{b7} 2 exit gates");
        assert_eq!(kind(&steps[1]), "Control step \u{b7} exit gate");
        assert_eq!(kind(&steps[0]), "Tool call");
    }
}
