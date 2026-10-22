use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    Anthropic,
    Openai,
    OpenaiCompat,
    Systemone,
    Bedrock,
}

impl ProviderType {
    pub const CHOICES: [ProviderType; 4] = [
        ProviderType::Anthropic,
        ProviderType::Openai,
        ProviderType::OpenaiCompat,
        ProviderType::Systemone,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "Anthropic",
            ProviderType::Openai => "OpenAI",
            ProviderType::OpenaiCompat => "OpenAI-compatible",
            ProviderType::Systemone => "System One",
            ProviderType::Bedrock => "Bedrock",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "Claude models",
            ProviderType::Openai => "GPT models",
            ProviderType::OpenaiCompat => "Ollama, LM Studio, vLLM…",
            ProviderType::Systemone => "decision models",
            ProviderType::Bedrock => "AWS",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "anthropic",
            ProviderType::Openai => "openai",
            ProviderType::OpenaiCompat => "local",
            ProviderType::Systemone => "systemone",
            ProviderType::Bedrock => "bedrock",
        }
    }

    pub fn key_name(self) -> Option<&'static str> {
        match self {
            ProviderType::Anthropic => Some("ANTHROPIC_API_KEY"),
            ProviderType::Openai => Some("OPENAI_API_KEY"),
            ProviderType::Systemone => Some("SYSTEMONE_API_KEY"),
            ProviderType::OpenaiCompat | ProviderType::Bedrock => None,
        }
    }

    pub fn decision(self) -> bool {
        self == ProviderType::Systemone
    }

    pub fn lists_models(self) -> bool {
        matches!(
            self,
            ProviderType::Anthropic
                | ProviderType::Openai
                | ProviderType::OpenaiCompat
                | ProviderType::Systemone
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryOrigin {
    Workspace,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyState {
    None,
    Set,
    Missing,
    InFile,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelType {
    Chat,
    Decision,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderItem {
    pub name: String,
    pub kind: ProviderType,
    pub api_key: Option<String>,
    pub key_names: Vec<String>,
    pub key: KeyState,
    pub base_url: Option<String>,
    pub origin: EntryOrigin,
    pub used_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FallbackItem {
    pub provider: String,
    pub model: String,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleItem {
    pub role: String,
    pub standard: bool,
    pub provider: String,
    pub model: String,
    pub temperature: Option<f32>,
    pub fallbacks: Vec<FallbackItem>,
    pub kind: Option<ModelType>,
    pub description: Option<String>,
    pub origin: EntryOrigin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceItem {
    pub model: String,
    pub input: f64,
    pub output: f64,
    pub cache_write: Option<f64>,
    pub cache_read: Option<f64>,
    #[serde(default)]
    pub tiers: Vec<PriceTierItem>,
    #[serde(default)]
    pub fetched: bool,
    pub origin: EntryOrigin,
    pub used_by: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceTierItem {
    pub above: u64,
    pub input: Option<f64>,
    pub output: Option<f64>,
    pub cache_write: Option<f64>,
    pub cache_read: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PricesFetched {
    pub view: ModelsView,
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub kept: Vec<String>,
    pub not_found: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelsView {
    pub file: String,
    pub global_file: String,
    pub global_workspace: bool,
    pub blocked: Option<String>,
    pub providers: Vec<ProviderItem>,
    pub roles: Vec<RoleItem>,
    pub pricing: Vec<PriceItem>,
    pub unpriced: Vec<String>,
    pub problems: Vec<String>,
}

impl ModelsView {
    pub fn missing_keys(&self) -> usize {
        self.providers
            .iter()
            .filter(|provider| provider.key == KeyState::Missing)
            .count()
    }

    pub fn provider(&self, name: &str) -> Option<&ProviderItem> {
        self.providers.iter().find(|provider| provider.name == name)
    }

    pub fn role(&self, name: &str) -> Option<&RoleItem> {
        self.roles.iter().find(|role| role.role == name)
    }

    pub fn price(&self, model: &str) -> Option<&PriceItem> {
        self.pricing.iter().find(|price| price.model == model)
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty() && self.roles.is_empty() && self.pricing.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderEdit {
    pub name: String,
    pub kind: ProviderType,
    pub base_url: Option<String>,
    pub key_name: Option<String>,
    pub key_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleEdit {
    pub role: String,
    pub provider: String,
    pub model: String,
    pub temperature: Option<f32>,
    pub fallbacks: Vec<FallbackItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceEdit {
    pub model: String,
    pub input: f64,
    pub output: f64,
    pub cache_write: Option<f64>,
    pub cache_read: Option<f64>,
    #[serde(default)]
    pub tiers: Option<Vec<PriceTierItem>>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProviderProbe {
    pub ok: bool,
    pub listed: bool,
    pub models: Vec<String>,
    pub millis: u64,
    pub error: Option<String>,
}

pub fn standard_role_note(role: &str) -> Option<&'static str> {
    Some(match role {
        "default" => "every role without its own model",
        "chat" => "conversations",
        "planner" => "drafts plans",
        "outliner" => "outlines drafts",
        "solver" => "writes a plan's final answer",
        "repair" => "fixes malformed structured output",
        "judge" => "yes/no verdicts for infer gates",
        "decider" => "answers decide gates",
        _ => return None,
    })
}

pub fn falls_back_to(role: &str) -> Option<&'static str> {
    match role {
        "default" => None,
        "outliner" => Some("planner"),
        "chat" | "planner" | "solver" | "repair" | "judge" => Some("default"),
        _ => None,
    }
}

pub const STANDARD_ROLES: [&str; 8] = [
    "default", "chat", "planner", "outliner", "solver", "repair", "judge", "decider",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_view_round_trips_and_counts_missing_keys() {
        let view = ModelsView {
            file: "./.graph/config.toml".to_string(),
            providers: vec![ProviderItem {
                name: "systemone".to_string(),
                kind: ProviderType::Systemone,
                api_key: Some("${SYSTEMONE_API_KEY}".to_string()),
                key_names: vec!["SYSTEMONE_API_KEY".to_string()],
                key: KeyState::Missing,
                base_url: None,
                origin: EntryOrigin::Workspace,
                used_by: vec!["decider".to_string()],
            }],
            ..Default::default()
        };
        let text = serde_json::to_string(&view).unwrap();
        assert!(text.contains(r#""kind":"systemone""#), "{text}");
        assert_eq!(serde_json::from_str::<ModelsView>(&text).unwrap(), view);
        assert_eq!(view.missing_keys(), 1);
    }

    #[test]
    fn standard_roles_fall_back_like_the_engine() {
        assert_eq!(falls_back_to("outliner"), Some("planner"));
        assert_eq!(falls_back_to("judge"), Some("default"));
        assert_eq!(falls_back_to("decider"), None);
        assert!(STANDARD_ROLES
            .iter()
            .all(|role| standard_role_note(role).is_some()));
    }
}
