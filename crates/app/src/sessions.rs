use dive_config::StorageBackend;
use dive_core::run::Identity;
use dive_core::store::{Page, RunStatus, SessionFilter, SessionMeta};
use dive_core::{SessionKind, Store};
use dive_runtime::ops::session;
use dive_runtime::runtime::Runtime;
use loon_dive_ipc::{
    RunIdentity, SessionOrigin, SessionPage, SessionQuery, SessionSummary, PAGE_SIZE,
};
use std::collections::BTreeSet;
use std::time::Duration;

const MOST_PER_PAGE: usize = 1000;
const LOST_LOOKUP: Duration = Duration::from_secs(3);

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or_default()
}

pub fn shared(runtime: &Runtime) -> bool {
    matches!(
        dive_runtime::runtime::storage_backend(&runtime.config, runtime.options()),
        Ok(StorageBackend::Postgres)
    )
}

pub fn identity(identity: &Identity) -> RunIdentity {
    RunIdentity {
        user: identity.user.clone(),
        tenant: identity.tenant.clone(),
        deployment: identity.deployment.clone(),
        environment: identity.environment.clone(),
    }
}

pub fn listed(meta: &SessionMeta, now: i64) -> SessionSummary {
    let session = session::SessionSummary::from(meta);
    SessionSummary {
        deployment: session.deployment.clone(),
        environment: session.environment.clone(),
        running: meta.active_run.is_some() && meta.held(now),
        ..crate::chat::summary(&session)
    }
}

pub fn filter(
    query: &SessionQuery,
    shared: bool,
    me: &Identity,
    project: Option<&str>,
) -> SessionFilter {
    let base = SessionFilter {
        kind: Some(SessionKind::Chat),
        ..session::in_project(project)
    };
    if !shared {
        return base;
    }
    SessionFilter {
        tenant: Some(me.tenant.clone()),
        owner: (!query.everyone).then(|| me.user.clone()),
        deployment: query.origin.as_ref().map(|o| o.deployment.clone()),
        environment: query.origin.as_ref().map(|o| o.environment.clone()),
        project: if query.everyone { None } else { base.project },
        ..base
    }
}

pub fn page(query: &SessionQuery) -> Page {
    Page {
        offset: query.offset,
        limit: match query.limit {
            0 => PAGE_SIZE,
            limit => limit.min(MOST_PER_PAGE),
        },
    }
}

pub async fn list(runtime: &Runtime, query: &SessionQuery) -> anyhow::Result<SessionPage> {
    let store = runtime.store()?;
    let shared = shared(runtime);
    let me = runtime.identity();
    let filter = filter(query, shared, &me, runtime.project());
    let listed_page = store.list_sessions(&filter, page(query)).await?;
    let now = now_ms();
    Ok(SessionPage {
        sessions: listed_page
            .sessions
            .iter()
            .map(|meta| listed(meta, now))
            .collect(),
        more: listed_page.more,
        shared,
        me: identity(&me),
    })
}

pub fn distinct_origins(found: Vec<dive_core::store::SessionOrigin>) -> Vec<SessionOrigin> {
    found
        .into_iter()
        .filter(|origin| !origin.deployment.is_empty())
        .map(|origin| SessionOrigin {
            deployment: origin.deployment,
            environment: origin.environment,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub async fn origins(runtime: &Runtime) -> anyhow::Result<Vec<SessionOrigin>> {
    let store = runtime.store()?;
    let found = session::origins(
        store.as_ref(),
        &runtime.identity().tenant,
        Some(SessionKind::Chat),
    )
    .await?;
    Ok(distinct_origins(found))
}

pub async fn live(store: &dyn Store, id: &str) -> Option<RunIdentity> {
    let meta = store.get_session(id).await.ok().flatten()?;
    let run = meta.active_run.clone().filter(|_| meta.held(now_ms()))?;
    let run = store.get_run(&run).await.ok().flatten()?;
    (run.status == RunStatus::Running).then_some(RunIdentity {
        user: run.owner,
        tenant: run.tenant,
        deployment: run.deployment,
        environment: run.environment,
    })
}

pub fn lost_message(seq: Option<u64>) -> String {
    match seq {
        Some(seq) => format!("Lost the session store; this turn stopped at seq {seq}"),
        None => "Lost the session store; this turn stopped".to_string(),
    }
}

pub async fn lost(store: &dyn Store, session: Option<&str>) -> String {
    let seq = match session {
        Some(id) => tokio::time::timeout(LOST_LOOKUP, store.load_entries(id, None))
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|entries| entries.last().map(|entry| entry.seq)),
        None => None,
    };
    lost_message(seq)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn me() -> Identity {
        Identity {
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

    #[test]
    fn a_local_store_lists_this_project_s_chats_as_before() {
        let filter = filter(&SessionQuery::default(), false, &me(), Some("p"));
        assert_eq!(filter.kind, Some(SessionKind::Chat));
        assert_eq!(filter.project, Some(Some("p".to_string())));
        assert_eq!(filter.owner, None);
        assert_eq!(filter.tenant, None);
    }

    #[test]
    fn a_shared_store_lists_mine_by_default_and_everyone_s_on_request() {
        let mine = filter(&SessionQuery::default(), true, &me(), None);
        assert_eq!(mine.tenant.as_deref(), Some("acme"));
        assert_eq!(mine.owner.as_deref(), Some("ada@example.com"));
        assert_eq!(mine.project, Some(None));
        let everyone = filter(
            &SessionQuery {
                everyone: true,
                origin: Some(production()),
                ..SessionQuery::default()
            },
            true,
            &me(),
            None,
        );
        assert_eq!(everyone.tenant.as_deref(), Some("acme"));
        assert_eq!(everyone.owner, None);
        assert_eq!(everyone.deployment.as_deref(), Some("api"));
        assert_eq!(everyone.environment.as_deref(), Some("production"));
        assert_eq!(everyone.project, None);
    }

    #[test]
    fn pages_hold_a_hundred_unless_a_refresh_asks_for_what_is_loaded() {
        assert_eq!(page(&SessionQuery::default()), Page::first(100));
        let refresh = SessionQuery {
            limit: 300,
            ..SessionQuery::default()
        };
        assert_eq!(page(&refresh), Page::first(300));
        let next = SessionQuery {
            offset: 100,
            ..SessionQuery::default()
        };
        assert_eq!(page(&next).offset, 100);
    }

    #[test]
    fn a_lost_store_names_the_last_saved_seq_when_it_can() {
        assert_eq!(
            lost_message(Some(41)),
            "Lost the session store; this turn stopped at seq 41"
        );
        assert_eq!(
            lost_message(None),
            "Lost the session store; this turn stopped"
        );
    }

    #[tokio::test]
    async fn sessions_list_with_their_owner_and_origin() {
        let store = dive_store::MemoryStore::new();
        let mut theirs = me();
        theirs.user = "bo@example.com".into();
        theirs.deployment = "api".into();
        theirs.environment = "production".into();
        for identity in [me(), theirs.clone(), theirs] {
            store
                .create_session(dive_core::store::NewSession::chat("hi", "chat", &identity))
                .await
                .unwrap();
        }
        let mut worker = me();
        worker.deployment = "worker".into();
        store
            .create_session(dive_core::store::NewSession::plan(
                "digest", "digest", &worker,
            ))
            .await
            .unwrap();
        let all = store
            .list_sessions(&SessionFilter::default(), Page::ALL)
            .await
            .unwrap();
        assert_eq!(
            distinct_origins(
                store
                    .session_origins("acme", Some(SessionKind::Chat))
                    .await
                    .unwrap()
            ),
            vec![
                production(),
                SessionOrigin {
                    deployment: "desktop".into(),
                    environment: "local".into(),
                },
            ]
        );
        let row = all
            .sessions
            .iter()
            .find(|meta| meta.owner == "bo@example.com")
            .map(|meta| listed(meta, now_ms()))
            .unwrap();
        assert_eq!(row.deployment, "api");
        assert!(!row.running);
        assert_eq!(live(&store, &row.id).await, None);
    }
}
