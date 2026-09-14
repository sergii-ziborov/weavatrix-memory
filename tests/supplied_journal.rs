mod common;

use common::{event, fact, node, ts};
use weavatrix_memory::{
    BytesTokenEstimator, ContextCompiler, ContextRequest, EntityId, EventStore, Evidence,
    ExpectedVersion, InMemoryStore, MemoryEvent, MemoryProjection, StoredEvent, StreamId,
    commit_journal, replay, replay_owned,
};

fn bootstrap(task: &str) -> weavatrix_memory::NewEvent<MemoryEvent> {
    event(
        "event:bootstrap",
        1,
        MemoryEvent::NodeUpserted {
            node: node(task, "task", "compile prior memory"),
        },
    )
}

fn run_events(
    run: &str,
    sequence: u64,
    detail: &str,
) -> [weavatrix_memory::NewEvent<MemoryEvent>; 2] {
    let attempt = format!("attempt:{run}:{sequence}");
    [
        event(
            &format!("event:{run}:{sequence}:attempt"),
            10 + i64::try_from(sequence).unwrap_or(0),
            MemoryEvent::NodeUpserted {
                node: node(&attempt, "node_failed", detail),
            },
        ),
        event(
            &format!("event:{run}:{sequence}:fact"),
            10 + i64::try_from(sequence).unwrap_or(0),
            MemoryEvent::FactRecorded {
                fact: fact(
                    &format!("fact:{run}:{sequence}"),
                    "task:prior",
                    "follows_attempt",
                    &attempt,
                    10,
                    10 + i64::try_from(sequence).unwrap_or(0),
                )
                .with_evidence(
                    Evidence::new("run_event", format!("run:{run}"))
                        .unwrap()
                        .with_locator(format!("seq:{sequence}")),
                ),
            },
        ),
    ]
}

fn one_plus_offset(events: &[StoredEvent<MemoryEvent>]) -> Vec<StoredEvent<MemoryEvent>> {
    events
        .iter()
        .cloned()
        .map(|mut event| {
            event.metadata.global_position = event.metadata.global_position.saturating_add(1);
            event.metadata.stream_version = event.metadata.stream_version.saturating_add(1);
            event
        })
        .collect()
}

#[test]
fn commit_journal_assigns_independent_stream_versions() {
    let [attempt_a, fact_a] = run_events("A", 0, "gate rejected");
    let [attempt_b, fact_b] = run_events("B", 0, "повторная проверка");
    let stored = commit_journal([
        (
            StreamId::new("stream:bootstrap").unwrap(),
            vec![bootstrap("task:prior")],
        ),
        (
            StreamId::new("stream:run-A").unwrap(),
            vec![attempt_a, fact_a],
        ),
        (
            StreamId::new("stream:run-B").unwrap(),
            vec![attempt_b, fact_b],
        ),
    ])
    .unwrap();
    assert_eq!(
        stored
            .iter()
            .map(|event| (
                event.metadata.stream_id.as_str().to_owned(),
                event.metadata.global_position,
                event.metadata.stream_version
            ))
            .collect::<Vec<_>>(),
        vec![
            ("stream:bootstrap".to_owned(), 0, 0),
            ("stream:run-A".to_owned(), 1, 0),
            ("stream:run-A".to_owned(), 2, 1),
            ("stream:run-B".to_owned(), 3, 0),
            ("stream:run-B".to_owned(), 4, 1),
        ]
    );
}

#[test]
fn supplied_runs_replay_compile_and_keep_evidence() {
    let [attempt_a, fact_a] = run_events("A", 4, "evidence gate rejected");
    let [attempt_b, fact_b] = run_events("B", 1, "ещё одна попытка");
    let stored = commit_journal([
        (
            StreamId::new("stream:bootstrap").unwrap(),
            vec![bootstrap("task:prior")],
        ),
        (
            StreamId::new("stream:run-A").unwrap(),
            vec![attempt_a, fact_a],
        ),
        (
            StreamId::new("stream:run-B").unwrap(),
            vec![attempt_b, fact_b],
        ),
    ])
    .unwrap();
    let borrowed: MemoryProjection = replay(&stored).unwrap();
    let owned: MemoryProjection = replay_owned(stored.clone()).unwrap();
    let clock = weavatrix_memory::ProjectionClock::new(ts(20), ts(20));
    assert_eq!(borrowed.view_ref(clock).into_owned(), owned.view(clock));
    let request = ContextRequest::new(
        vec![EntityId::new("task:prior").unwrap()],
        ts(20),
        ts(20),
        2_000,
    )
    .unwrap();
    let bundle = ContextCompiler::new(BytesTokenEstimator::default())
        .compile(&owned, &request)
        .unwrap();
    assert_eq!(bundle.view.facts.len(), 2);
    assert!(bundle.view.facts.iter().all(|fact| {
        fact.relation == "follows_attempt"
            && fact
                .evidence
                .iter()
                .any(|item| item.source.starts_with("run:"))
    }));
    assert!(
        bundle
            .view
            .nodes
            .iter()
            .any(|node| node.label.contains("ещё"))
    );
}

#[test]
fn several_events_on_one_run_keep_stream_versions() {
    let [first_attempt, first_fact] = run_events("A", 1, "first");
    let [second_attempt, second_fact] = run_events("A", 2, "second");
    let stored = commit_journal([
        (
            StreamId::new("stream:bootstrap").unwrap(),
            vec![bootstrap("task:prior")],
        ),
        (
            StreamId::new("stream:run-A").unwrap(),
            vec![first_attempt, first_fact, second_attempt, second_fact],
        ),
    ])
    .unwrap();
    assert_eq!(stored[1].metadata.stream_version, 0);
    assert_eq!(stored[4].metadata.stream_version, 3);
    replay::<_, MemoryProjection>(&stored).unwrap();
}

#[test]
fn plus_one_cursors_fail_strict_replay() {
    let [attempt, fact] = run_events("A", 0, "gate rejected");
    let stored = commit_journal([(
        StreamId::new("stream:run-A").unwrap(),
        vec![bootstrap("task:prior"), attempt, fact],
    )])
    .unwrap();
    assert!(replay::<_, MemoryProjection>(&one_plus_offset(&stored)).is_err());
}

#[test]
fn tiny_budget_keeps_the_seed_and_reports_omissions() {
    let [attempt, fact] = run_events("A", 0, "gate rejected");
    let stored = commit_journal([
        (
            StreamId::new("stream:bootstrap").unwrap(),
            vec![bootstrap("task:prior")],
        ),
        (StreamId::new("stream:run-A").unwrap(), vec![attempt, fact]),
    ])
    .unwrap();
    let projection: MemoryProjection = replay(&stored).unwrap();
    let seed_tokens = {
        let request = ContextRequest::new(
            vec![EntityId::new("task:prior").unwrap()],
            ts(20),
            ts(20),
            20,
        )
        .unwrap();
        ContextCompiler::new(BytesTokenEstimator::default())
            .compile(&projection, &request)
            .unwrap()
    };
    assert_eq!(seed_tokens.view.facts.len(), 0);
    assert!(seed_tokens.receipt.omitted_by_budget >= 1);
}

#[test]
fn append_to_existing_run_stream_does_not_inherit_global_count() {
    let [first_attempt, first_fact] = run_events("A", 1, "first");
    let mut store = InMemoryStore::default();
    store
        .append(
            &StreamId::new("stream:bootstrap").unwrap(),
            ExpectedVersion::NoStream,
            &[bootstrap("task:prior")],
        )
        .unwrap();
    store
        .append(
            &StreamId::new("stream:run-A").unwrap(),
            ExpectedVersion::NoStream,
            &[first_attempt, first_fact],
        )
        .unwrap();
    let [later_attempt, later_fact] = run_events("A", 2, "later");
    store
        .append(
            &StreamId::new("stream:run-A").unwrap(),
            ExpectedVersion::Any,
            &[later_attempt, later_fact],
        )
        .unwrap();
    let stored = store.load_all(None, usize::MAX);
    assert_eq!(stored[0].metadata.global_position, 0);
    assert_eq!(stored[1].metadata.stream_version, 0);
    assert_eq!(stored[3].metadata.stream_version, 2);
    replay::<_, MemoryProjection>(&stored).unwrap();
}
