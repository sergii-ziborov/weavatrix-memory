mod common;

use common::{event, fact, node, ts};
use weavatrix_memory::{
    EventStore, Evidence, ExpectedVersion, FactId, InMemoryStore, MemoryEvent, MemoryProjection,
    ProjectionClock, ProjectionSnapshot, StreamId, replay, replay_owned, replay_tracked, resume,
};

fn retract(
    id: &str,
    recorded_at: i64,
    fact: &str,
    valid_until: i64,
) -> weavatrix_memory::NewEvent<MemoryEvent> {
    event(
        id,
        recorded_at,
        MemoryEvent::FactRetracted {
            fact_id: FactId::new(fact).unwrap(),
            valid_until: ts(valid_until),
            evidence: vec![Evidence::new("test", id).unwrap()],
        },
    )
}

fn repeated_retractions() -> (
    MemoryProjection,
    Vec<weavatrix_memory::StoredEvent<MemoryEvent>>,
) {
    let original = fact("fact:old", "task:1", "affects", "file:1", 0, 1);
    let pending = vec![
        event(
            "event:task",
            1,
            MemoryEvent::NodeUpserted {
                node: node("task:1", "task", "Task"),
            },
        ),
        event(
            "event:file",
            1,
            MemoryEvent::NodeUpserted {
                node: node("file:1", "file", "File"),
            },
        ),
        event(
            "event:fact",
            1,
            MemoryEvent::FactRecorded { fact: original },
        ),
        retract("event:r1", 20, "fact:old", 10),
        retract("event:r2", 30, "fact:old", 15),
    ];
    let mut store = InMemoryStore::default();
    store
        .append(
            &StreamId::new("stream:retract").unwrap(),
            ExpectedVersion::NoStream,
            &pending,
        )
        .unwrap();
    let events = store.load_all(None, usize::MAX);
    let projection = replay::<_, MemoryProjection>(&events).unwrap();
    (projection, events)
}

#[test]
fn prefix_and_full_history_agree_at_an_intermediate_knowledge_cut() {
    let (full, events) = repeated_retractions();
    let prefix: MemoryProjection = replay(&events[..4]).unwrap();
    let clock = ProjectionClock::new(ts(12), ts(25));
    assert_eq!(prefix.view(clock), full.view(clock));
    assert_eq!(prefix.view(clock), prefix.view_ref(clock).into_owned());
    assert!(prefix.view(clock).facts.is_empty());
}

#[test]
fn later_retraction_is_a_correction_not_the_minimum_cutoff() {
    let (full, _) = repeated_retractions();
    let after_second = ProjectionClock::new(ts(12), ts(35));
    assert_eq!(full.view(after_second).facts.len(), 1);
    assert!(
        full.view(ProjectionClock::new(ts(16), ts(35)))
            .facts
            .is_empty()
    );
}

#[test]
fn snapshot_plus_tail_matches_full_replay_and_owned() {
    let (_, events) = repeated_retractions();
    let (prefix, cursor) = replay_tracked::<_, MemoryProjection>(&events[..4]).unwrap();
    let (resumed, _) = resume(
        ProjectionSnapshot {
            cursor,
            projection: prefix,
        },
        &events[4..],
    )
    .unwrap();
    let complete: MemoryProjection = replay(&events).unwrap();
    let owned: MemoryProjection = replay_owned(events.clone()).unwrap();
    let clock = ProjectionClock::new(ts(12), ts(25));
    assert_eq!(resumed.view(clock), complete.view(clock));
    assert_eq!(owned.view(clock), complete.view(clock));
    assert_eq!(complete.view(clock), complete.view_ref(clock).into_owned());
}

#[test]
fn same_timestamp_uses_later_journal_position() {
    let original = fact("fact:old", "task:1", "affects", "file:1", 0, 1);
    let pending = vec![
        event(
            "event:task",
            1,
            MemoryEvent::NodeUpserted {
                node: node("task:1", "task", "Task"),
            },
        ),
        event(
            "event:file",
            1,
            MemoryEvent::NodeUpserted {
                node: node("file:1", "file", "File"),
            },
        ),
        event(
            "event:fact",
            1,
            MemoryEvent::FactRecorded { fact: original },
        ),
        retract("event:r1", 20, "fact:old", 10),
        retract("event:r2", 20, "fact:old", 18),
    ];
    let mut store = InMemoryStore::default();
    store
        .append(
            &StreamId::new("stream:same-time").unwrap(),
            ExpectedVersion::NoStream,
            &pending,
        )
        .unwrap();
    let projection: MemoryProjection = replay(&store.load_all(None, usize::MAX)).unwrap();
    assert_eq!(
        projection
            .view(ProjectionClock::new(ts(12), ts(25)))
            .facts
            .len(),
        1
    );
    assert!(
        projection
            .view(ProjectionClock::new(ts(19), ts(25)))
            .facts
            .is_empty()
    );
}

#[cfg(feature = "json")]
#[test]
fn json_snapshot_accepts_legacy_single_retraction_objects() {
    let (projection, _) = repeated_retractions();
    let encoded = blazingly_json::to_value(&projection).unwrap();
    let mut legacy = encoded.clone();
    let first = encoded["retractions"]["fact:old"][0].clone();
    legacy["retractions"]["fact:old"] = first;
    let decoded: MemoryProjection = blazingly_json::from_value(legacy).unwrap();
    let clock = ProjectionClock::new(ts(12), ts(25));
    assert_eq!(decoded.view(clock), projection.view(clock));
}
