use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Number,
    Integer,
    Boolean,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub title: String,
    pub kind: FieldKind,
    pub required: bool,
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
        .map(|properties| {
            properties
                .iter()
                .map(|(name, property)| Field {
                    name: name.clone(),
                    title: property
                        .get("title")
                        .or_else(|| property.get("description"))
                        .and_then(Value::as_str)
                        .unwrap_or(name)
                        .to_string(),
                    kind: match property.get("type").and_then(Value::as_str) {
                        Some("number") => FieldKind::Number,
                        Some("integer") => FieldKind::Integer,
                        Some("boolean") => FieldKind::Boolean,
                        _ => FieldKind::Text,
                    },
                    required: required.contains(&name.as_str()),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn answer(fields: &[Field], raw: &[(String, String)]) -> Result<Value, String> {
    let mut object = Map::new();
    for field in fields {
        let text = raw
            .iter()
            .find(|(name, _)| *name == field.name)
            .map(|(_, value)| value.trim())
            .unwrap_or_default();
        if text.is_empty() && field.kind != FieldKind::Boolean {
            if field.required {
                return Err(format!("{} is required", field.title));
            }
            continue;
        }
        let value = match field.kind {
            FieldKind::Text => Value::String(text.to_string()),
            FieldKind::Boolean => Value::Bool(text == "true"),
            FieldKind::Integer => text
                .parse::<i64>()
                .map(Value::from)
                .map_err(|_| format!("{} must be a whole number", field.title))?,
            FieldKind::Number => text
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .ok_or_else(|| format!("{} must be a number", field.title))?,
        };
        object.insert(field.name.clone(), value);
    }
    Ok(Value::Object(object))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "repo": {"type": "string", "description": "Repository"},
                "count": {"type": "integer"},
                "draft": {"type": "boolean"}
            },
            "required": ["repo"]
        })
    }

    #[test]
    fn fields_come_from_the_schema_properties() {
        let fields = fields(&schema());
        let repo = fields.iter().find(|f| f.name == "repo").unwrap();
        assert_eq!(repo.title, "Repository");
        assert!(repo.required);
        assert_eq!(
            fields.iter().find(|f| f.name == "count").unwrap().kind,
            FieldKind::Integer
        );
    }

    #[test]
    fn answers_are_typed_and_required_fields_are_enforced() {
        let fields = fields(&schema());
        let raw = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            answer(
                &fields,
                &raw(&[("repo", "graph"), ("count", "3"), ("draft", "true")])
            )
            .unwrap(),
            json!({"repo": "graph", "count": 3, "draft": true})
        );
        assert!(answer(&fields, &raw(&[("count", "3")]))
            .unwrap_err()
            .contains("required"));
        assert!(answer(&fields, &raw(&[("repo", "g"), ("count", "x")])).is_err());
    }
}
