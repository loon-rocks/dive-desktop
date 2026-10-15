use super::AgentsState;
use crate::ds::chip::Chip;
use crate::ds::Kind;
use leptos::prelude::*;

pub fn kind_of(tool: &str) -> Kind {
    if tool.starts_with("plan__") {
        Kind::Plan
    } else if tool.starts_with("agent__") {
        Kind::Agent
    } else {
        Kind::Tool
    }
}

#[component]
pub fn AgentDetail(state: AgentsState) -> impl IntoView {
    view! {
        {move || state.current().map(|agent| view! {
            <section class="detail-panel" aria-label="Agent details">
                <h2>"Details"</h2>
                <dl class="facts">
                    <dt>"model"</dt>
                    <dd><code>{agent.model.clone()}</code></dd>
                    <dt>"tools"</dt>
                    <dd class="chips">
                        {if agent.tools.is_empty() {
                            view! { <span class="muted">"none"</span> }.into_any()
                        } else {
                            agent.tools.iter().map(|tool| view! { <Chip kind=kind_of(tool) name=tool.clone() /> }).collect_view().into_any()
                        }}
                    </dd>
                    <dt>"subagents"</dt>
                    <dd class="chips">{chips(&agent.subagents)}</dd>
                    <dt>"handoffs"</dt>
                    <dd class="chips">{chips(&agent.handoffs)}</dd>
                    <dt>"source"</dt>
                    <dd title=agent.path.clone().unwrap_or_default()>{agent.source.clone()}</dd>
                </dl>
                <h2>"YAML"</h2>
                <pre class="yaml">{agent.yaml.clone()}</pre>
            </section>
        })}
    }
}

fn chips(names: &[String]) -> AnyView {
    if names.is_empty() {
        return view! { <span class="muted">"none"</span> }.into_any();
    }
    names
        .iter()
        .map(|name| view! { <Chip kind=Kind::Agent name=name.clone() /> })
        .collect_view()
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_pick_their_chip_kind() {
        assert_eq!(kind_of("plan__unreleased_changes"), Kind::Plan);
        assert_eq!(kind_of("agent__reviewer"), Kind::Agent);
        assert_eq!(kind_of("github__tool__git_log"), Kind::Tool);
    }
}
