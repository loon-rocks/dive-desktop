use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    Anthropic,
    Openai,
    OpenaiCompat,
    Systemone,
    Bedrock,
    Gemini,
}

impl ProviderType {
    pub const CHOICES: [ProviderType; 5] = [
        ProviderType::Anthropic,
        ProviderType::Openai,
        ProviderType::OpenaiCompat,
        ProviderType::Systemone,
        ProviderType::Gemini,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "Anthropic",
            ProviderType::Openai => "OpenAI",
            ProviderType::OpenaiCompat => "OpenAI-compatible",
            ProviderType::Systemone => "System One",
            ProviderType::Bedrock => "Bedrock",
            ProviderType::Gemini => "Gemini",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "Claude models",
            ProviderType::Openai => "GPT models",
            ProviderType::OpenaiCompat => "Ollama, LM Studio, vLLM…",
            ProviderType::Systemone => "decision models",
            ProviderType::Bedrock => "AWS",
            ProviderType::Gemini => "image models",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ProviderType::Anthropic => "anthropic",
            ProviderType::Openai => "openai",
            ProviderType::OpenaiCompat => "local",
            ProviderType::Systemone => "systemone",
            ProviderType::Bedrock => "bedrock",
            ProviderType::Gemini => "gemini",
        }
    }

    pub fn key_name(self) -> Option<&'static str> {
        match self {
            ProviderType::Anthropic => Some("ANTHROPIC_API_KEY"),
            ProviderType::Openai => Some("OPENAI_API_KEY"),
            ProviderType::Systemone => Some("SYSTEMONE_API_KEY"),
            ProviderType::Gemini => Some("GEMINI_API_KEY"),
            ProviderType::OpenaiCompat | ProviderType::Bedrock => None,
        }
    }

    pub fn serves(self) -> ModelType {
        match self {
            ProviderType::Systemone => ModelType::Decision,
            ProviderType::Gemini => ModelType::Image,
            _ => ModelType::Chat,
        }
    }

    pub fn lists_models(self) -> bool {
        matches!(
            self,
            ProviderType::Anthropic
                | ProviderType::Openai
                | ProviderType::OpenaiCompat
                | ProviderType::Systemone
                | ProviderType::Gemini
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
    InEnv,
    Missing,
    InFile,
    Unreadable,
}

impl KeyState {
    pub fn available(self) -> bool {
        matches!(self, KeyState::Set | KeyState::InEnv)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelType {
    #[default]
    Chat,
    Decision,
    Image,
}

impl ModelType {
    pub const ALL: [ModelType; 3] = [ModelType::Chat, ModelType::Decision, ModelType::Image];

    pub fn label(self) -> &'static str {
        match self {
            ModelType::Chat => "LLM",
            ModelType::Decision => "Decision",
            ModelType::Image => "Image",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            ModelType::Chat => "LLMs",
            ModelType::Decision => "decision models",
            ModelType::Image => "image models",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            ModelType::Chat => "llm",
            ModelType::Decision => "decide",
            ModelType::Image => "image",
        }
    }

    pub fn is_chat(&self) -> bool {
        *self == ModelType::Chat
    }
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
    #[serde(default)]
    pub images: Option<bool>,
}

impl FallbackItem {
    pub fn takes_images(&self) -> bool {
        self.images.unwrap_or(true)
    }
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
    #[serde(default)]
    pub images: Option<bool>,
    pub origin: EntryOrigin,
}

impl RoleItem {
    pub fn takes_images(&self) -> bool {
        self.images.unwrap_or(true)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceItem {
    pub model: String,
    pub input: f64,
    pub output: f64,
    #[serde(default)]
    pub output_image: Option<f64>,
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
    #[serde(default)]
    pub builtin_descriptions: std::collections::BTreeMap<String, String>,
}

impl ModelsView {
    pub fn builtin_description(&self, role: &str) -> Option<&str> {
        self.builtin_descriptions.get(role).map(String::as_str)
    }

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
    #[serde(default)]
    pub kind: Option<ModelType>,
    pub role: String,
    pub provider: String,
    pub model: String,
    pub temperature: Option<f32>,
    #[serde(default)]
    pub description: Option<String>,
    pub fallbacks: Vec<FallbackItem>,
    #[serde(default)]
    pub images: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceEdit {
    pub model: String,
    pub input: f64,
    pub output: f64,
    #[serde(default)]
    pub output_image: Option<f64>,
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
        "architect" => "designs networks: network_drafter and network_editor",
        "drafter" => "drafts each tool, plan and agent the architect sketches",
        "planner" => "drafts plans",
        "outliner" => "outlines drafts",
        "solver" => "writes a plan's final answer",
        "repair" => "fixes malformed structured output",
        "judge" => "yes/no verdicts for infer gates",
        "decider" => "answers decide gates",
        "image" => "draws images for builtin__generate_image",
        _ => return None,
    })
}

pub fn falls_back_to(role: &str) -> Option<&'static str> {
    match role {
        "default" => None,
        "chat" | "architect" | "drafter" | "planner" | "outliner" | "solver" | "repair"
        | "judge" => Some("default"),
        _ => None,
    }
}

pub const STANDARD_ROLES: [&str; 11] = [
    "default",
    "chat",
    "architect",
    "drafter",
    "planner",
    "outliner",
    "solver",
    "repair",
    "judge",
    "decider",
    "image",
];

pub fn standard_role_type(role: &str) -> Option<ModelType> {
    match role {
        "decider" => Some(ModelType::Decision),
        "image" => Some(ModelType::Image),
        _ if STANDARD_ROLES.contains(&role) => Some(ModelType::Chat),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_view_round_trips_and_counts_missing_keys() {
        let view = ModelsView {
            file: "./.dive/config.toml".to_string(),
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
        assert_eq!(falls_back_to("outliner"), Some("default"));
        assert_eq!(falls_back_to("architect"), Some("default"));
        assert_eq!(standard_role_type("architect"), Some(ModelType::Chat));
        assert_eq!(falls_back_to("judge"), Some("default"));
        assert_eq!(falls_back_to("decider"), None);
        assert_eq!(falls_back_to("image"), None);
        assert_eq!(standard_role_type("image"), Some(ModelType::Image));
        assert_eq!(standard_role_type("judge"), Some(ModelType::Chat));
        assert_eq!(standard_role_type("hero_art"), None);
        assert!(STANDARD_ROLES
            .iter()
            .all(|role| standard_role_note(role).is_some()));
    }
}
