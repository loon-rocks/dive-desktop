use super::ChatState;
use leptos::prelude::*;
use loon_dive_ipc::{
    EntryView, RunIdentity, SessionOrigin, SessionQuery, SessionSummary, SessionView,
};

const MINUTE: i64 = 60_000;

fn me() -> RunIdentity {
    RunIdentity {
        user: "ada@example.com".into(),
        tenant: "acme".into(),
        deployment: "desktop".into(),
        environment: "local".into(),
    }
}

fn production() -> SessionOrigin {
    SessionOrigin {
        deployment: "api".into(),
        environment: "production".into(),
    }
}

struct Row {
    id: &'static str,
    title: &'static str,
    user: &'static str,
    origin: (&'static str, &'static str),
    agents: (&'static str, &'static str),
    minutes: i64,
    running: bool,
}

fn summary(row: &Row, now: i64) -> SessionSummary {
    SessionSummary {
        id: row.id.into(),
        title: row.title.into(),
        message_count: 4,
        updated_at: now - row.minutes * MINUTE,
        owner: row.agents.0.into(),
        active: row.agents.1.into(),
        user: row.user.into(),
        deployment: row.origin.0.into(),
        environment: row.origin.1.into(),
        running: row.running,
    }
}

fn rows() -> Vec<Row> {
    vec![
        Row {
            id: "shared-refund",
            title: "Refund for duplicate invoice",
            user: "bo@example.com",
            origin: ("api", "production"),
            agents: ("support", "billing"),
            minutes: 4,
            running: false,
        },
        Row {
            id: "shared-order",
            title: "Where is order 4471",
            user: "cy@example.com",
            origin: ("api", "production"),
            agents: ("chat", "chat"),
            minutes: 1,
            running: true,
        },
        Row {
            id: "shared-latency",
            title: "Why lookup_invoice took 410ms",
            user: "ada@example.com",
            origin: ("desktop", "local"),
            agents: ("chat", "chat"),
            minutes: 12,
            running: false,
        },
        Row {
            id: "shared-address",
            title: "Change shipping address",
            user: "bo@example.com",
            origin: ("api", "production"),
            agents: ("support", "support"),
            minutes: 130,
            running: false,
        },
        Row {
            id: "shared-email",
            title: "Update billing email",
            user: "dee@example.com",
            origin: ("api", "staging"),
            agents: ("chat", "chat"),
            minutes: 360,
            running: false,
        },
    ]
}

fn user(text: &str, at: i64) -> EntryView {
    EntryView::User {
        text: text.into(),
        at: Some(at),
        images: Vec::new(),
    }
}

fn agent(author: &str, text: &str) -> EntryView {
    EntryView::Agent {
        author: author.into(),
        text: text.into(),
    }
}

fn view(summary: SessionSummary, entries: Vec<EntryView>) -> SessionView {
    SessionView {
        summary,
        entries,
        usage: Vec::new(),
        attachments: Vec::new(),
        editable: Default::default(),
        spans: Vec::new(),
        live: None,
    }
}

pub fn stage(state: ChatState, name: &str) -> bool {
    let shown = match name {
        "shared-list" | "shared-filter" | "shared-unknown" => "shared-refund",
        "shared-live" => "shared-order",
        "shared-lost" => "shared-latency",
        _ => return false,
    };
    let now = js_sys::Date::now() as i64;
    let sessions: Vec<SessionSummary> = rows().iter().map(|row| summary(row, now)).collect();
    let mut summary = sessions
        .iter()
        .find(|session| session.id == shown)
        .cloned()
        .unwrap_or_default();
    let at = summary.updated_at;
    let mut shown_view = match name {
        "shared-live" => view(
            summary.clone(),
            vec![user("Where's my order? It was due Tuesday.", at)],
        ),
        "shared-lost" => view(
            summary.clone(),
            vec![
                user("Why did lookup_invoice take 410ms here?", at),
                agent(
                    "chat",
                    "The call spent 380ms waiting on the app's invoice endpoint.",
                ),
                user("Summarize last week's failed runs", at),
            ],
        ),
        _ => {
            if name == "shared-list" || name == "shared-filter" {
                summary.active = "chat".into();
                summary.owner = "chat".into();
            }
            view(
                summary.clone(),
                vec![
                    user(
                        "I was charged twice for invoice 2024-118. Can I get one refunded?",
                        at,
                    ),
                    agent(
                        &summary.active,
                        "I found two charges for that invoice on the same day. I've refunded the second one; it should reach your card in 3 to 5 days.",
                    ),
                ],
            )
        }
    };
    if name == "shared-live" {
        shown_view.live = Some(RunIdentity {
            user: "cy@example.com".into(),
            tenant: "acme".into(),
            deployment: "api".into(),
            environment: "production".into(),
        });
    }
    state.new_chat();
    state.shared.set(true);
    state.me.set(me());
    state.query.set(SessionQuery {
        everyone: true,
        ..SessionQuery::default()
    });
    state.more.set(true);
    state.sessions.set(sessions);
    state.origins.set(vec![
        production(),
        SessionOrigin {
            deployment: "api".into(),
            environment: "staging".into(),
        },
        SessionOrigin {
            deployment: "desktop".into(),
            environment: "local".into(),
        },
    ]);
    state.selected.set(Some(shown.to_string()));
    state.view.set(Some(shown_view));
    state
        .lost
        .set((name == "shared-lost").then(|| super::LostTurn {
            session_id: shown.to_string(),
            run_id: "run-lost".into(),
            last_seq: 41,
            text: "Summarize last week's failed runs".into(),
            images: Vec::new(),
        }));
    state.filtering.set(name == "shared-filter");
    true
}
