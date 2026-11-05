use crate::{AgentInfo, PlanItem};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanCall {
    pub at: String,
    pub target: String,
    #[serde(default)]
    pub agent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Referenced<'a> {
    Tool(&'a str),
    Agent(&'a str),
    Plan(&'a str),
}

impl Referenced<'_> {
    fn called_as(&self) -> String {
        match self {
            Referenced::Tool(name) => name.to_string(),
            Referenced::Agent(name) => format!("agent__{name}"),
            Referenced::Plan(name) => format!("plan__{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Via {
    pub label: String,
    pub pattern: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub via: Vec<Via>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UsedBy {
    pub agents: Vec<User>,
    pub plans: Vec<User>,
}

impl UsedBy {
    pub fn is_empty(&self) -> bool {
        self.agents.is_empty() && self.plans.is_empty()
    }

    pub fn len(&self) -> usize {
        self.agents.len() + self.plans.len()
    }
}

pub fn glob_matches(pattern: &str, name: &str) -> bool {
    let segments: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = segments.as_slice() else {
        return pattern == name;
    };
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    for segment in middle {
        match rest.find(segment) {
            Some(at) => rest = &rest[at + segment.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

fn matching(pattern: &str, called_as: &str, label: &str) -> Option<Via> {
    if pattern == "*" {
        return None;
    }
    if pattern == called_as {
        return Some(Via {
            label: label.to_string(),
            pattern: None,
        });
    }
    (pattern.contains('*') && glob_matches(pattern, called_as)).then(|| Via {
        label: label.to_string(),
        pattern: Some(pattern.to_string()),
    })
}

fn push(via: &mut Vec<Via>, found: Option<Via>) {
    if let Some(found) = found {
        if !via.contains(&found) {
            via.push(found);
        }
    }
}

pub fn used_by(item: Referenced, agents: &[AgentInfo], plans: &[PlanItem]) -> UsedBy {
    let called_as = item.called_as();
    let mut agent_users: Vec<User> = agents
        .iter()
        .filter(|agent| !matches!(item, Referenced::Agent(name) if name == agent.name))
        .filter_map(|agent| {
            let mut via = Vec::new();
            if let Referenced::Agent(name) = item {
                if agent.subagents.iter().any(|other| other == name) {
                    push(
                        &mut via,
                        Some(Via {
                            label: "subagent".into(),
                            pattern: None,
                        }),
                    );
                }
                if agent.handoffs.iter().any(|other| other == name) {
                    push(
                        &mut via,
                        Some(Via {
                            label: "handoff".into(),
                            pattern: None,
                        }),
                    );
                }
            }
            for pattern in &agent.tools {
                push(&mut via, matching(pattern, &called_as, "tools"));
            }
            (!via.is_empty()).then(|| User {
                name: agent.name.clone(),
                via,
            })
        })
        .collect();
    let mut plan_users: Vec<User> = plans
        .iter()
        .filter(|plan| !matches!(item, Referenced::Plan(name) if name == plan.identifier))
        .filter_map(|plan| {
            let mut via = Vec::new();
            for call in &plan.calls {
                let label = match call.agent {
                    true => format!("step {} agent", call.at),
                    false => format!("step {}", call.at),
                };
                push(&mut via, matching(&call.target, &called_as, &label));
            }
            (!via.is_empty()).then(|| User {
                name: plan.identifier.clone(),
                via,
            })
        })
        .collect();
    agent_users.sort_by(|a, b| a.name.cmp(&b.name));
    plan_users.sort_by(|a, b| a.name.cmp(&b.name));
    UsedBy {
        agents: agent_users,
        plans: plan_users,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Origin;

    fn agent(name: &str, tools: &[&str], subagents: &[&str], handoffs: &[&str]) -> AgentInfo {
        let strings = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
        AgentInfo {
            scope: Default::default(),
            missing: Vec::new(),
            name: name.into(),
            description: String::new(),
            model: "chat".into(),
            tools: strings(tools),
            subagents: strings(subagents),
            handoffs: strings(handoffs),
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            path: None,
            yaml: String::new(),
            system_prompt: String::new(),
        }
    }

    fn plan(identifier: &str, calls: &[(&str, &str, bool)]) -> PlanItem {
        PlanItem {
            scope: Default::default(),
            missing: Vec::new(),
            identifier: identifier.into(),
            name: identifier.into(),
            description: String::new(),
            steps: calls.len(),
            origin: Origin::User,
            source: String::new(),
            official: false,
            overrides: false,
            mode: String::new(),
            agent_steps: Vec::new(),
            output_schema: None,
            step_items: Vec::new(),
            output: serde_json::Value::Null,
            calls: calls
                .iter()
                .map(|(at, target, agent)| PlanCall {
                    at: at.to_string(),
                    target: target.to_string(),
                    agent: *agent,
                })
                .collect(),
        }
    }

    fn plain(label: &str) -> Via {
        Via {
            label: label.into(),
            pattern: None,
        }
    }

    fn glob(label: &str, pattern: &str) -> Via {
        Via {
            label: label.into(),
            pattern: Some(pattern.into()),
        }
    }

    #[test]
    fn globs_match_like_dive_does() {
        assert!(glob_matches("linear__*", "linear__get_issue"));
        assert!(glob_matches("*__get_issue", "linear__get_issue"));
        assert!(glob_matches("linear__*_issue", "linear__get_issue"));
        assert!(glob_matches("a*b*c", "aXbYc"));
        assert!(!glob_matches("linear__*", "github__get_issue"));
        assert!(!glob_matches("a*bc", "abc_"));
        assert!(glob_matches("exact", "exact"));
        assert!(!glob_matches("exact", "exactly"));
    }

    #[test]
    fn a_tool_is_used_by_agents_naming_or_matching_it_and_plans_calling_it_at_any_depth() {
        let agents = [
            agent("triager", &["linear__get_issue"], &[], &[]),
            agent("standup", &["linear__*"], &[], &[]),
            agent("chat", &["*"], &[], &[]),
            agent("other", &["github__*"], &[], &[]),
        ];
        let plans = [
            plan(
                "weekly_digest",
                &[
                    ("fetch", "linear__get_issue", false),
                    ("each/lookup", "linear__get_issue", false),
                ],
            ),
            plan("release_notes", &[("E0", "linear__*", true)]),
            plan("unrelated", &[("a", "github__list", false)]),
        ];
        let used = used_by(Referenced::Tool("linear__get_issue"), &agents, &plans);
        assert_eq!(
            used.agents,
            [
                User {
                    name: "standup".into(),
                    via: vec![glob("tools", "linear__*")]
                },
                User {
                    name: "triager".into(),
                    via: vec![plain("tools")]
                },
            ]
        );
        assert_eq!(
            used.plans,
            [
                User {
                    name: "release_notes".into(),
                    via: vec![glob("step E0 agent", "linear__*")]
                },
                User {
                    name: "weekly_digest".into(),
                    via: vec![plain("step fetch"), plain("step each/lookup")]
                },
            ]
        );
        assert_eq!(used.len(), 4);
    }

    #[test]
    fn an_agent_is_used_by_subagent_handoff_and_tool_links_but_never_by_itself() {
        let agents = [
            agent("lead", &[], &["triager"], &[]),
            agent("chat", &[], &[], &["triager"]),
            agent("planner", &["agent__*"], &[], &[]),
            agent("triager", &["agent__triager"], &["triager"], &[]),
        ];
        let plans = [plan("sweep", &[("route", "agent__triager", false)])];
        let used = used_by(Referenced::Agent("triager"), &agents, &plans);
        assert_eq!(
            used.agents,
            [
                User {
                    name: "chat".into(),
                    via: vec![plain("handoff")]
                },
                User {
                    name: "lead".into(),
                    via: vec![plain("subagent")]
                },
                User {
                    name: "planner".into(),
                    via: vec![glob("tools", "agent__*")]
                },
            ]
        );
        assert_eq!(
            used.plans,
            [User {
                name: "sweep".into(),
                via: vec![plain("step route")]
            }]
        );
    }

    #[test]
    fn a_plan_is_used_by_agents_and_other_plans_that_call_it() {
        let agents = [agent("chat", &["plan__unreleased_changes"], &[], &[])];
        let plans = [
            plan("release", &[("gather", "plan__unreleased_changes", false)]),
            plan(
                "unreleased_changes",
                &[("self", "plan__unreleased_changes", false)],
            ),
        ];
        let used = used_by(Referenced::Plan("unreleased_changes"), &agents, &plans);
        assert_eq!(
            used.agents,
            [User {
                name: "chat".into(),
                via: vec![plain("tools")]
            }]
        );
        assert_eq!(
            used.plans,
            [User {
                name: "release".into(),
                via: vec![plain("step gather")]
            }]
        );
    }

    #[test]
    fn nothing_uses_an_item_no_one_names() {
        let used = used_by(
            Referenced::Plan("lonely"),
            &[agent("chat", &["*"], &[], &[])],
            &[plan("other", &[("a", "*", true)])],
        );
        assert!(used.is_empty());
    }
}
