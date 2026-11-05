use loon_dive_ipc::{PlanItem, RecordedShape, StepItem, ToolInfo};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Declared,
    Recorded(i64),
    Builtin,
    Unverified,
    Ends,
    Unknown,
}

impl Source {
    pub fn label(&self) -> &'static str {
        match self {
            Source::Declared => "Declared",
            Source::Recorded(_) => "Recorded",
            Source::Builtin => "Built in",
            Source::Unverified => "Unverified",
            Source::Ends | Source::Unknown => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Reader {
    Step(String),
    Output(String),
    Plan { plan: String, step: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Whole,
    Each,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Field {
    pub name: String,
    pub typ: String,
    pub description: String,
    pub children: Vec<Field>,
    pub array: bool,
    pub uses: Vec<(Reader, Use, String)>,
    pub guessed: bool,
    pub required: bool,
    pub default: Option<String>,
}

impl Field {
    pub fn readers(&self) -> Vec<Reader> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<Reader>) {
        for (reader, _, _) in &self.uses {
            if !out.contains(reader) {
                out.push(reader.clone());
            }
        }
        for child in &self.children {
            child.collect(out);
        }
    }

    pub fn own(&self, wanted: Use) -> Vec<Reader> {
        let mut out = Vec::new();
        for (reader, used, _) in &self.uses {
            if *used == wanted && !out.contains(reader) {
                out.push(reader.clone());
            }
        }
        out
    }

    pub fn places(&self, reader: &Reader) -> Vec<String> {
        let mut out = Vec::new();
        self.gather(reader, &mut out);
        out
    }

    pub fn own_places(&self, reader: &Reader) -> Vec<String> {
        let mut out = Vec::new();
        for (who, _, at) in &self.uses {
            if who == reader && !out.contains(at) {
                out.push(at.clone());
            }
        }
        out
    }

    fn gather(&self, reader: &Reader, out: &mut Vec<String>) {
        for at in self.own_places(reader) {
            if !out.contains(&at) {
                out.push(at);
            }
        }
        for child in &self.children {
            child.gather(reader, out);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub source: Source,
    pub fields: Vec<Field>,
    pub whole: Vec<(Reader, String)>,
    pub example: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ref {
    pub reader: Reader,
    pub root: String,
    pub path: Vec<String>,
    pub each: bool,
    pub at: String,
}

pub struct Catalog<'a> {
    pub tools: &'a [ToolInfo],
    pub recorded: &'a [RecordedShape],
    pub plans: &'a [PlanItem],
}

fn segments(text: &str) -> Vec<String> {
    text.split('.')
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.chars().all(|c| c.is_ascii_digit()) {
                "[]".to_string()
            } else {
                s.to_string()
            }
        })
        .collect()
}

type Target = (String, Vec<String>);

fn resolve(
    name: &str,
    steps: &HashSet<String>,
    item: Option<&Target>,
    scopes: &[Option<Target>],
) -> Option<Target> {
    let parts = segments(name);
    let first = parts.first()?.as_str();
    match first {
        "index" | "accumulator" => None,
        "input" => Some(("input".to_string(), parts[1..].to_vec())),
        "item" => item.map(|(root, path)| {
            let mut full = path.clone();
            full.push("[]".to_string());
            full.extend(parts[1..].iter().cloned());
            (root.clone(), full)
        }),
        _ if steps.contains(first) => Some((first.to_string(), parts[1..].to_vec())),
        _ => scopes.iter().rev().flatten().next().map(|(root, path)| {
            let mut full = path.clone();
            full.push("[]".to_string());
            full.extend(parts.iter().cloned());
            (root.clone(), full)
        }),
    }
}

pub fn template_refs(
    text: &str,
    steps: &HashSet<String>,
    item: Option<&Target>,
) -> Vec<(String, Vec<String>, bool)> {
    let mut out = Vec::new();
    let mut scopes: Vec<Option<Target>> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        let Some(close) = rest[open..].find("}}") else {
            break;
        };
        let tag = rest[open + 2..open + close].trim();
        rest = &rest[open + close + 2..];
        if tag.is_empty() || tag.starts_with('!') || tag == "." {
            continue;
        }
        if let Some(name) = tag.strip_prefix('#').or_else(|| tag.strip_prefix('^')) {
            let target = resolve(name.trim(), steps, item, &scopes);
            if let Some((root, path)) = &target {
                out.push((root.clone(), path.clone(), true));
            }
            scopes.push(target);
        } else if tag.starts_with('/') {
            scopes.pop();
        } else if let Some((root, path)) = resolve(tag, steps, item, &scopes) {
            out.push((root, path, false));
        }
    }
    out
}

fn strings<'a>(value: &'a Value, at: &str, out: &mut Vec<(String, &'a str)>) {
    match value {
        Value::String(text) => out.push((at.to_string(), text)),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .for_each(|(i, v)| strings(v, &format!("{at}.{i}"), out)),
        Value::Object(map) => map
            .iter()
            .for_each(|(k, v)| strings(v, &format!("{at}.{k}"), out)),
        _ => {}
    }
}

fn over_target(step: &StepItem, steps: &HashSet<String>) -> Option<Target> {
    if !matches!(step.tool.as_str(), "map" | "filter" | "reduce") {
        return None;
    }
    let over = step.input.get("over")?.as_str()?.trim();
    let inner = over.strip_prefix("{{")?.strip_suffix("}}")?.trim();
    resolve(inner, steps, None, &[])
}

pub fn plan_refs(steps: &[StepItem], output: &Value) -> Vec<Ref> {
    let ids: HashSet<String> = steps.iter().map(|s| s.id.clone()).collect();
    let mut out = Vec::new();
    let mut push = |reader: Reader, at: String, text: &str, item: Option<&Target>| {
        for (root, path, each) in template_refs(text, &ids, item) {
            let entry = Ref {
                reader: reader.clone(),
                root,
                path,
                each,
                at: at.clone(),
            };
            if !out.contains(&entry) {
                out.push(entry);
            }
        }
    };
    for step in steps {
        let item = over_target(step, &ids);
        let mut texts = Vec::new();
        strings(&step.input, &format!("{}.input", step.id), &mut texts);
        for (at, text) in texts {
            push(Reader::Step(step.id.clone()), at, text, item.as_ref());
        }
    }
    if let Value::Object(map) = output {
        for (key, value) in map {
            let mut texts = Vec::new();
            strings(value, &format!("output.{key}"), &mut texts);
            for (at, text) in texts {
                push(Reader::Output(key.clone()), at, text, None);
            }
        }
    }
    out
}

fn type_name(schema: &Value) -> String {
    let base = match schema.get("type") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(types)) => types
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" or "),
        _ if schema.get("properties").is_some() => "object".to_string(),
        _ => "any".to_string(),
    };
    if base == "array" {
        match schema.get("items") {
            Some(items) => format!("{}[]", type_name(items)),
            None => "any[]".to_string(),
        }
    } else {
        base
    }
}

fn field(name: &str, schema: &Value) -> Field {
    let items = schema.get("items");
    let array = schema.get("type").and_then(Value::as_str) == Some("array");
    let children = match (array, items) {
        (true, Some(items)) => fields(items),
        _ => fields(schema),
    };
    Field {
        name: name.to_string(),
        typ: type_name(schema),
        description: schema
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        children,
        array,
        ..Field::default()
    }
}

pub fn fields(schema: &Value) -> Vec<Field> {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|props| {
            props
                .iter()
                .map(|(name, s)| {
                    let mut f = field(name, s);
                    f.required = required.contains(&name.as_str());
                    f.default = s.get("default").map(Value::to_string);
                    f
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn input_shape(schema: Option<&Value>, steps: &[StepItem], output: &Value) -> Shape {
    let mut shape = Shape {
        source: Source::Declared,
        fields: schema.map(fields).unwrap_or_default(),
        whole: Vec::new(),
        example: None,
    };
    shape.fields.sort_by_key(|f| !f.required);
    let refs = plan_refs(steps, output)
        .into_iter()
        .filter(|r| r.root == "input")
        .map(|r| (r.reader, r.path, r.each, r.at));
    apply(&mut shape, refs);
    shape
}

#[derive(Debug, Clone, PartialEq)]
pub enum OutValue {
    Ref(String),
    Literal(String),
    Template(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutRow {
    pub name: String,
    pub typ: String,
    pub value: OutValue,
}

fn json_type(value: &Value) -> String {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
    .to_string()
}

fn single_template(text: &str) -> Option<&str> {
    let inner = text.trim().strip_prefix("{{")?.strip_suffix("}}")?.trim();
    (!inner.contains("{{") && !inner.starts_with(['#', '^', '/'])).then_some(inner)
}

pub fn output_rows(
    output: &Value,
    output_schema: Option<&Value>,
    input_schema: Option<&Value>,
    steps: &[StepItem],
    catalog: &Catalog,
) -> Vec<OutRow> {
    let Value::Object(map) = output else {
        return Vec::new();
    };
    let declared = output_schema.map(fields).unwrap_or_default();
    let inputs = input_schema.map(fields).unwrap_or_default();
    let ids: HashSet<String> = steps.iter().map(|s| s.id.clone()).collect();
    map.iter()
        .map(|(name, value)| {
            let declared_type = declared
                .iter()
                .find(|f| &f.name == name)
                .map(|f| f.typ.clone());
            let (value, inferred) = match value {
                Value::String(text) => match single_template(text) {
                    Some(reference) => {
                        let typ = resolve(reference, &ids, None, &[]).and_then(|(root, path)| {
                            if root == "input" {
                                return find(&inputs, &path).map(|f| f.typ.clone());
                            }
                            let index = steps.iter().position(|s| s.id == root)?;
                            let shape = base(steps, index, catalog);
                            find(&shape.fields, &path).map(|f| f.typ.clone())
                        });
                        (OutValue::Ref(reference.to_string()), typ)
                    }
                    None if text.contains("{{") => {
                        let refs = template_refs(text, &ids, None)
                            .into_iter()
                            .map(|(root, path, _)| {
                                let tail: Vec<&String> =
                                    path.iter().filter(|p| p.as_str() != "[]").collect();
                                std::iter::once(root.as_str())
                                    .chain(tail.iter().map(|p| p.as_str()))
                                    .collect::<Vec<_>>()
                                    .join(".")
                            })
                            .collect();
                        (OutValue::Template(refs), Some("string".to_string()))
                    }
                    None => (
                        OutValue::Literal(value.to_string()),
                        Some("string".to_string()),
                    ),
                },
                other => (OutValue::Literal(other.to_string()), Some(json_type(other))),
            };
            OutRow {
                name: name.clone(),
                typ: declared_type.or(inferred).unwrap_or_default(),
                value,
            }
        })
        .collect()
}

pub fn attach(fields: &mut Vec<Field>, path: &[String], reader: &Reader, used: Use, at: &str) {
    let path: Vec<&String> = path.iter().filter(|s| s.as_str() != "[]").collect();
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    let index = match fields.iter().position(|f| &f.name == *first) {
        Some(index) => index,
        None => {
            fields.push(Field {
                name: first.to_string(),
                typ: "type unknown".to_string(),
                guessed: true,
                ..Field::default()
            });
            fields.len() - 1
        }
    };
    let target = &mut fields[index];
    if rest.is_empty() {
        let entry = (reader.clone(), used, at.to_string());
        if !target.uses.contains(&entry) {
            target.uses.push(entry);
        }
    } else {
        let rest: Vec<String> = rest.iter().map(|s| s.to_string()).collect();
        attach(&mut target.children, &rest, reader, used, at);
    }
}

fn input_schema(step: &StepItem) -> Option<&Value> {
    step.input
        .get("output_schema")
        .or_else(|| step.input.get("outputSchema"))
        .filter(|s| s.is_object())
}

fn described(name: &str, typ: &str, description: &str) -> Value {
    json!({ name: { "type": typ, "description": description } })
}

fn builtin(name: &str, schema: Value) -> Field {
    field(name, &schema)
}

fn find<'a>(fields: &'a [Field], path: &[String]) -> Option<&'a Field> {
    let path: Vec<&String> = path.iter().filter(|s| s.as_str() != "[]").collect();
    let (first, rest) = path.split_first()?;
    let found = fields.iter().find(|f| &f.name == *first)?;
    if rest.is_empty() {
        Some(found)
    } else {
        let rest: Vec<String> = rest.iter().map(|s| s.to_string()).collect();
        find(&found.children, &rest)
    }
}

fn list(name: &str, description: &str, children: Vec<Field>, item: &str) -> Field {
    Field {
        name: name.to_string(),
        typ: format!("{item}[]"),
        description: description.to_string(),
        children,
        array: true,
        ..Field::default()
    }
}

fn scalar(name: &str, typ: &str, description: &str) -> Field {
    let schema = described(name, typ, description);
    builtin(name, schema[name].clone())
}

fn control(
    step: &StepItem,
    steps: &[StepItem],
    index: usize,
    catalog: &Catalog,
) -> Option<Vec<Field>> {
    let ids: HashSet<String> = steps.iter().map(|s| s.id.clone()).collect();
    let schema_children = |key: &str| {
        step.input
            .get(key)
            .or_else(|| step.input.get("output_schema"))
            .map(fields)
            .unwrap_or_default()
    };
    match step.tool.as_str() {
        "filter" => {
            let items = over_target(step, &ids)
                .and_then(|(root, path)| {
                    let position = steps[..index].iter().position(|s| s.id == root)?;
                    let source = base(steps, position, catalog);
                    find(&source.fields, &path).map(|f| f.children.clone())
                })
                .unwrap_or_default();
            let mut out = vec![
                list(
                    "items",
                    "The items that passed, in their original order.",
                    items.clone(),
                    "object",
                ),
                list("dropped", "The items that didn't pass.", items, "object"),
                scalar("count", "integer", "How many items passed."),
                scalar("dropped_count", "integer", "How many items didn't pass."),
            ];
            if step.input.get("decide").is_some() {
                out.push(Field {
                    name: "probabilities".to_string(),
                    typ: "number[]".to_string(),
                    description: "Each item's probability, in list order.".to_string(),
                    array: true,
                    ..Field::default()
                });
            }
            Some(out)
        }
        "map" => Some(vec![
            list(
                "results",
                "Each item's result, in input order.",
                Vec::new(),
                "object",
            ),
            scalar("count", "integer", "How many items ran."),
            list(
                "failed",
                "With onError: skip, the items that failed.",
                vec![
                    scalar("error", "string", "Why it failed."),
                    scalar(
                        "index",
                        "integer",
                        "The failed item's position in the list.",
                    ),
                    scalar("item", "object", "The failed item."),
                ],
                "object",
            ),
            scalar(
                "failed_count",
                "integer",
                "With onError: skip, how many items failed.",
            ),
        ]),
        "reduce" => Some(vec![
            scalar("result", "object", "The final value of the accumulator."),
            scalar("count", "integer", "How many items ran."),
        ]),
        "route" => Some(vec![
            scalar(
                "branch",
                "string",
                "Which branch ran, then or else, or the case name.",
            ),
            scalar(
                "reason",
                "string",
                "Why the gate decided as it did, for infer and decide gates.",
            ),
            scalar("result", "object", "The output of the branch that ran."),
            scalar("verdict", "boolean", "Whether the condition held."),
        ]),
        "agent" => {
            let mut output = scalar("output", "object", "The answer, matching outputSchema.");
            output.children = schema_children("outputSchema");
            Some(vec![
                scalar(
                    "final",
                    "boolean",
                    "False when the round limit ran out before a complete answer.",
                ),
                scalar(
                    "iterations",
                    "integer",
                    "How many model rounds the step took.",
                ),
                output,
                list(
                    "tools_called",
                    "Each tool call, with the round it happened in.",
                    vec![scalar(
                        "round",
                        "integer",
                        "The round the call happened in.",
                    )],
                    "object",
                ),
            ])
        }
        "ask" => {
            let mut answer = scalar("answer", "object", "The answer, matching outputSchema.");
            answer.children = schema_children("outputSchema");
            Some(vec![
                answer,
                scalar(
                    "answered",
                    "boolean",
                    "False when the person declined or nobody could be asked.",
                ),
                scalar(
                    "reason",
                    "string",
                    "When answered is false: declined or unavailable.",
                ),
            ])
        }
        _ => None,
    }
}

fn base(steps: &[StepItem], index: usize, catalog: &Catalog) -> Shape {
    let step = &steps[index];
    let shape = |source: Source, fields: Vec<Field>, example: Option<Value>| Shape {
        source,
        fields,
        whole: Vec::new(),
        example,
    };
    if step.tool == "exit" {
        return shape(Source::Ends, Vec::new(), None);
    }
    if let Some(fields) = control(step, steps, index, catalog) {
        return shape(Source::Builtin, fields, None);
    }
    if let Some(schema) = input_schema(step) {
        return shape(Source::Declared, fields(schema), None);
    }
    tool_shape(&step.tool, catalog)
}

pub fn tool_shape(tool: &str, catalog: &Catalog) -> Shape {
    let shape = |source: Source, fields: Vec<Field>, example: Option<Value>| Shape {
        source,
        fields,
        whole: Vec::new(),
        example,
    };
    if let Some(plan) = tool
        .strip_prefix("plan__")
        .and_then(|id| catalog.plans.iter().find(|p| p.identifier == id))
    {
        if let Some(schema) = &plan.output_schema {
            return shape(Source::Declared, fields(schema), None);
        }
    }
    if let Some(schema) = catalog
        .tools
        .iter()
        .find(|t| t.name == tool)
        .and_then(|t| t.output_schema.as_ref())
    {
        return shape(Source::Declared, fields(schema), None);
    }
    if let Some(recorded) = catalog.recorded.iter().find(|r| r.tool == tool) {
        return shape(
            Source::Recorded(recorded.seen_count),
            fields(&recorded.schema),
            Some(recorded.example.clone()),
        );
    }
    shape(Source::Unknown, Vec::new(), None)
}

fn apply(shape: &mut Shape, refs: impl Iterator<Item = (Reader, Vec<String>, bool, String)>) {
    for (reader, path, each, at) in refs {
        if path.iter().all(|s| s == "[]") {
            let entry = (reader, at);
            if !shape.whole.contains(&entry) {
                shape.whole.push(entry);
            }
            continue;
        }
        attach(
            &mut shape.fields,
            &path,
            &reader,
            if each { Use::Each } else { Use::Whole },
            &at,
        );
    }
    if shape.source == Source::Unknown && (!shape.fields.is_empty() || !shape.whole.is_empty()) {
        shape.source = Source::Unverified;
    }
}

pub fn step_shape(steps: &[StepItem], index: usize, output: &Value, catalog: &Catalog) -> Shape {
    let mut shape = base(steps, index, catalog);
    if shape.source == Source::Ends {
        return shape;
    }
    let id = &steps[index].id;
    let refs = plan_refs(steps, output)
        .into_iter()
        .filter(|r| &r.root == id)
        .map(|r| (r.reader, r.path, r.each, r.at));
    apply(&mut shape, refs);
    shape
}

pub fn tool_usage(tool: &str, catalog: &Catalog) -> Shape {
    let mut shape = tool_shape(tool, catalog);
    let mut refs = Vec::new();
    for plan in catalog.plans {
        let users: Vec<&String> = plan
            .step_items
            .iter()
            .filter(|s| s.tool == tool)
            .map(|s| &s.id)
            .collect();
        if users.is_empty() {
            continue;
        }
        for r in plan_refs(&plan.step_items, &plan.output) {
            if users.contains(&&r.root) {
                let step = match &r.reader {
                    Reader::Step(id) => id.clone(),
                    Reader::Output(key) => format!("output.{key}"),
                    Reader::Plan { step, .. } => step.clone(),
                };
                refs.push((
                    Reader::Plan {
                        plan: plan.identifier.clone(),
                        step,
                    },
                    r.path,
                    r.each,
                    format!("{}: {}", plan.identifier, r.at),
                ));
            }
        }
    }
    apply(&mut shape, refs.into_iter());
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_know_who_reads_them_and_what_they_default_to() {
        let schema = json!({
            "type": "object",
            "required": ["version"],
            "properties": {
                "version": { "type": "string", "description": "Release tag" },
                "formats": { "type": "string", "default": "" }
            }
        });
        let steps = vec![
            step(
                "E0",
                "user__snippet_status",
                json!({ "dir": "graph/{{input.version}}" }),
            ),
            step(
                "E3",
                "builtin__infer",
                json!({ "instruction": "{{input.formats}} {{input.version}}" }),
            ),
        ];
        let output = json!({ "version": "{{input.version}}" });
        let shape = input_shape(Some(&schema), &steps, &output);
        let version = shape.fields.iter().find(|f| f.name == "version").unwrap();
        assert!(version.required);
        assert_eq!(version.readers().len(), 3);
        assert_eq!(version.places(&Reader::Step("E0".into())), ["E0.input.dir"]);
        let formats = shape.fields.iter().find(|f| f.name == "formats").unwrap();
        assert_eq!(formats.default.as_deref(), Some("\"\""));
        assert!(!formats.required);
    }

    #[test]
    fn output_rows_say_where_each_value_comes_from() {
        let schema = json!({ "type": "object", "properties": { "version": { "type": "string" } } });
        let steps = vec![step(
            "E3",
            "builtin__infer",
            json!({ "output_schema": { "type": "object", "properties": { "migration_needed": { "type": "boolean" } } } }),
        )];
        let output = json!({
            "version": "{{input.version}}",
            "regenerated": true,
            "migration_needed": "{{E3.migration_needed}}",
            "note": "v{{input.version}} done"
        });
        let rows = output_rows(&output, None, Some(&schema), &steps, &catalog(&[], &[]));
        let row = |name: &str| rows.iter().find(|r| r.name == name).unwrap().clone();
        assert_eq!(row("version").value, OutValue::Ref("input.version".into()));
        assert_eq!(row("version").typ, "string");
        assert_eq!(row("regenerated").value, OutValue::Literal("true".into()));
        assert_eq!(row("regenerated").typ, "boolean");
        assert_eq!(row("migration_needed").typ, "boolean");
        assert_eq!(
            row("note").value,
            OutValue::Template(vec!["input.version".into()])
        );
    }

    fn step(id: &str, tool: &str, input: Value) -> StepItem {
        StepItem {
            id: id.into(),
            tool: tool.into(),
            reasoning: String::new(),
            input,
        }
    }

    fn catalog<'a>(recorded: &'a [RecordedShape], plans: &'a [PlanItem]) -> Catalog<'a> {
        Catalog {
            tools: &[],
            recorded,
            plans,
        }
    }

    fn changed_files() -> RecordedShape {
        RecordedShape {
            tool: "user__repo_changed_files".into(),
            schema: json!({
                "type": "object",
                "properties": {
                    "changes": { "type": "array", "items": { "type": "object", "properties": {
                        "path": { "type": "string" }, "status": { "type": "string" },
                        "additions": { "type": "integer" }, "binary": { "type": "boolean" }
                    } } },
                    "count": { "type": "integer" },
                    "files": { "type": "array", "items": { "type": "string" } }
                }
            }),
            example: json!({ "count": 2 }),
            seen_count: 299,
        }
    }

    fn review_steps() -> Vec<StepItem> {
        vec![
            step(
                "E1",
                "user__repo_changed_files",
                json!({ "base": "{{input.base}}" }),
            ),
            step(
                "E4e",
                "builtin__infer",
                json!({ "instruction": "{{#E1.changes}}- {{path}} ({{status}})\n{{/E1.changes}}" }),
            ),
            step(
                "E5",
                "builtin__infer",
                json!({ "instruction": "{{E1.count}} files\n{{#E1.changes}}{{path}} +{{additions}}{{/E1.changes}}" }),
            ),
        ]
    }

    #[test]
    fn sections_scope_bare_names_to_each_item() {
        let ids: HashSet<String> = ["E1".to_string()].into();
        let refs = template_refs(
            "{{#E1.changes}}{{path}}{{/E1.changes}}{{E1.count}}{{input.x}}",
            &ids,
            None,
        );
        assert_eq!(
            refs,
            vec![
                ("E1".to_string(), vec!["changes".to_string()], true),
                (
                    "E1".to_string(),
                    vec!["changes".to_string(), "[]".to_string(), "path".to_string()],
                    false
                ),
                ("E1".to_string(), vec!["count".to_string()], false),
                ("input".to_string(), vec!["x".to_string()], false),
            ]
        );
    }

    #[test]
    fn a_parent_counts_every_reader_inside_it_and_children_keep_their_own() {
        let recorded = [changed_files()];
        let shape = step_shape(&review_steps(), 0, &Value::Null, &catalog(&recorded, &[]));
        assert_eq!(shape.source, Source::Recorded(299));
        let changes = shape.fields.iter().find(|f| f.name == "changes").unwrap();
        assert_eq!(
            changes.readers(),
            vec![Reader::Step("E4e".into()), Reader::Step("E5".into())]
        );
        assert_eq!(changes.own(Use::Each).len(), 2);
        let additions = changes
            .children
            .iter()
            .find(|f| f.name == "additions")
            .unwrap();
        assert_eq!(additions.readers(), vec![Reader::Step("E5".into())]);
        let binary = changes
            .children
            .iter()
            .find(|f| f.name == "binary")
            .unwrap();
        assert!(binary.readers().is_empty());
        let files = shape.fields.iter().find(|f| f.name == "files").unwrap();
        assert_eq!(files.typ, "string[]");
    }

    #[test]
    fn plan_output_templates_are_readers_too() {
        let steps = vec![
            step("E0", "user__cliff_context", json!({})),
            step(
                "E1",
                "filter",
                json!({ "over": "{{E0.entries}}", "where": { "value": "{{item.version}}", "op": "not_empty" } }),
            ),
        ];
        let output = json!({ "releases": "{{E1.count}}" });
        let shape = step_shape(&steps, 1, &output, &catalog(&[], &[]));
        assert_eq!(shape.source, Source::Builtin);
        let count = shape.fields.iter().find(|f| f.name == "count").unwrap();
        assert_eq!(count.readers(), vec![Reader::Output("releases".into())]);
        assert_eq!(
            count.places(&Reader::Output("releases".into())),
            ["output.releases"]
        );
        let entries_reader = Reader::Step("E1".into());
        let source_shape = step_shape(&steps, 0, &output, &catalog(&[], &[]));
        assert_eq!(
            source_shape.fields[0].own_places(&entries_reader),
            ["E1.input.over"]
        );
        assert_eq!(
            source_shape.fields[0].children[0].places(&entries_reader),
            ["E1.input.where.value"]
        );
        let source = step_shape(&steps, 0, &output, &catalog(&[], &[]));
        assert_eq!(source.source, Source::Unverified);
        let entries = &source.fields[0];
        assert_eq!(entries.name, "entries");
        assert!(entries.guessed);
        assert_eq!(entries.children[0].name, "version");
    }

    #[test]
    fn filter_items_inherit_the_fields_of_the_list_they_filter() {
        let steps = vec![
            step(
                "E4e",
                "builtin__infer",
                json!({ "output_schema": { "type": "object", "properties": { "groups": { "type": "array", "items": { "type": "object", "properties": { "name": { "type": "string", "description": "2-5 words" } } } } } } }),
            ),
            step("E4e2", "filter", json!({ "over": "{{E4e.groups}}" })),
        ];
        let shape = step_shape(&steps, 1, &Value::Null, &catalog(&[], &[]));
        let items = shape.fields.iter().find(|f| f.name == "items").unwrap();
        assert_eq!(items.children[0].name, "name");
        let declared = step_shape(&steps, 0, &Value::Null, &catalog(&[], &[]));
        assert_eq!(declared.source, Source::Declared);
        assert_eq!(
            declared.fields[0].own(Use::Whole),
            vec![Reader::Step("E4e2".into())]
        );
    }

    #[test]
    fn exits_end_the_plan_and_unread_unknown_tools_have_no_shape() {
        let steps = vec![
            step("E0", "nothing__here", json!({})),
            step("E1", "exit", json!({})),
        ];
        assert_eq!(
            step_shape(&steps, 1, &Value::Null, &catalog(&[], &[])).source,
            Source::Ends
        );
        assert_eq!(
            step_shape(&steps, 0, &Value::Null, &catalog(&[], &[])).source,
            Source::Unknown
        );
    }

    #[test]
    fn tools_collect_readers_across_every_plan_that_calls_them() {
        let plan = PlanItem {
            scope: Default::default(),
            missing: Vec::new(),
            identifier: "dive_review_core".into(),
            name: String::new(),
            description: String::new(),
            steps: 3,
            origin: loon_dive_ipc::Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            mode: String::new(),
            agent_steps: Vec::new(),
            output_schema: None,
            step_items: review_steps(),
            output: Value::Null,
            calls: Vec::new(),
        };
        let recorded = [changed_files()];
        let plans = [plan];
        let shape = tool_usage("user__repo_changed_files", &catalog(&recorded, &plans));
        let count = shape.fields.iter().find(|f| f.name == "count").unwrap();
        assert_eq!(
            count.readers(),
            vec![Reader::Plan {
                plan: "dive_review_core".into(),
                step: "E5".into()
            }]
        );
    }
}
