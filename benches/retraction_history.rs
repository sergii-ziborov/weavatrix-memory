use std::{
    collections::BTreeMap,
    hint::black_box,
    time::{Duration, Instant},
};
use weavatrix_memory::{
    AgentId, Codec, CompactSnapshotCodec, EntityId, EventId, EventStore, Evidence, ExpectedVersion,
    FactId, InMemoryStore, JsonCodec, MemoryEvent, MemoryFact, MemoryNode, MemoryProjection,
    NewEvent, ProjectionClock, ProjectionSnapshot, ReplayCursor, SessionId, StreamId, Timestamp,
    replay,
};

fn main() {
    let node_count = env_usize("WEAVATRIX_BENCH_NODES", 10_000);
    let edges_per_node = env_usize("WEAVATRIX_BENCH_EDGES_PER_NODE", 3);
    let versions = env_usize("WEAVATRIX_BENCH_RETRACTION_VERSIONS", 2);
    let events = fixture(node_count, edges_per_node, versions);
    let edge_count = node_count * edges_per_node;
    let retracted = edge_count.div_ceil(10);
    let projection = replay::<_, MemoryProjection>(&events).unwrap();
    let clock = ProjectionClock::new(
        Timestamp::from_unix_micros(i64::MAX),
        Timestamp::from_unix_micros(i64::MAX),
    );
    let snapshot = ProjectionSnapshot {
        cursor: ReplayCursor {
            global_position: projection.last_global_position(),
            stream_versions: BTreeMap::from([(
                StreamId::new("retraction-benchmark").unwrap(),
                projection.last_global_position().unwrap_or(0),
            )]),
        },
        projection: projection.clone(),
    };
    let compact = CompactSnapshotCodec.encode(&snapshot).unwrap();
    let json = JsonCodec.encode(&snapshot).unwrap();
    let mut replay_samples = Vec::new();
    let mut view_samples = Vec::new();
    let mut compact_encode = Vec::new();
    let mut compact_decode = Vec::new();
    for iteration in 0..11 {
        record(
            iteration,
            &mut replay_samples,
            elapsed(|| black_box(replay::<_, MemoryProjection>(&events).unwrap())),
        );
        record(
            iteration,
            &mut view_samples,
            elapsed(|| black_box(projection.view(clock))),
        );
        record(
            iteration,
            &mut compact_encode,
            elapsed(|| black_box(CompactSnapshotCodec.encode(&snapshot).unwrap())),
        );
        record(
            iteration,
            &mut compact_decode,
            elapsed(|| black_box(CompactSnapshotCodec.decode(&compact).unwrap())),
        );
    }
    report(
        "retraction_replay",
        node_count,
        edge_count,
        median(&mut replay_samples),
    );
    report(
        "retraction_view",
        node_count,
        edge_count,
        median(&mut view_samples),
    );
    report(
        "retraction_compact_encode",
        node_count,
        edge_count,
        median(&mut compact_encode),
    );
    report(
        "retraction_compact_decode",
        node_count,
        edge_count,
        median(&mut compact_decode),
    );
    println!(
        "retraction_fixture facts={edge_count} retracted_facts={retracted} \
         versions={versions} compact_bytes={} json_bytes={}",
        compact.len(),
        json.len()
    );
}

fn fixture(
    node_count: usize,
    edges_per_node: usize,
    versions: usize,
) -> Vec<weavatrix_memory::StoredEvent<MemoryEvent>> {
    let agent = AgentId::new("bench-agent").unwrap();
    let session = SessionId::new("bench-session").unwrap();
    let evidence = Evidence::new("benchmark", "retraction-history").unwrap();
    let mut pending = Vec::with_capacity(node_count * (edges_per_node + 1) + node_count);
    for index in 0..node_count {
        pending.push(new_event(
            pending.len(),
            &agent,
            &session,
            MemoryEvent::NodeUpserted {
                node: MemoryNode::new(
                    EntityId::new(format!("node:{index}")).unwrap(),
                    "observation",
                    format!("retraction node {index}"),
                )
                .unwrap(),
            },
        ));
    }
    let mut facts = Vec::new();
    for source in 0..node_count {
        for offset in 1..=edges_per_node {
            let target = (source + offset) % node_count;
            let fact = MemoryFact::new(
                FactId::new(format!("fact:{source}:{target}")).unwrap(),
                EntityId::new(format!("node:{source}")).unwrap(),
                "supports",
                EntityId::new(format!("node:{target}")).unwrap(),
                Timestamp::from_unix_micros(1),
                Timestamp::from_unix_micros(1),
                agent.clone(),
                session.clone(),
                evidence.clone(),
            )
            .unwrap();
            pending.push(new_event(
                pending.len(),
                &agent,
                &session,
                MemoryEvent::FactRecorded { fact: fact.clone() },
            ));
            facts.push(fact);
        }
    }
    for (index, fact) in facts.iter().enumerate() {
        if !index.is_multiple_of(10) {
            continue;
        }
        for version in 1..=versions {
            let recorded = i64::try_from(20 * version).expect("version fits i64");
            pending.push(new_event_at(
                pending.len(),
                recorded,
                &agent,
                &session,
                MemoryEvent::FactRetracted {
                    fact_id: fact.id.clone(),
                    valid_until: Timestamp::from_unix_micros(10 + recorded),
                    evidence: vec![
                        Evidence::new("benchmark", format!("retract-{version}")).unwrap(),
                    ],
                },
            ));
        }
    }
    let mut store = InMemoryStore::default();
    store
        .append_owned(
            &StreamId::new("retraction-benchmark").unwrap(),
            ExpectedVersion::NoStream,
            pending,
        )
        .unwrap();
    store.load_all(None, usize::MAX)
}

fn new_event(
    index: usize,
    agent: &AgentId,
    session: &SessionId,
    payload: MemoryEvent,
) -> NewEvent<MemoryEvent> {
    new_event_at(index, 1, agent, session, payload)
}

fn new_event_at(
    index: usize,
    timestamp: i64,
    agent: &AgentId,
    session: &SessionId,
    payload: MemoryEvent,
) -> NewEvent<MemoryEvent> {
    NewEvent::new(
        EventId::new(format!("event:{index}")).unwrap(),
        payload.event_type(),
        Timestamp::from_unix_micros(timestamp),
        Timestamp::from_unix_micros(timestamp),
        agent.clone(),
        session.clone(),
        payload,
    )
    .unwrap()
}

fn elapsed<T>(operation: impl FnOnce() -> T) -> Duration {
    let started = Instant::now();
    black_box(operation());
    started.elapsed()
}

fn record(iteration: usize, samples: &mut Vec<Duration>, value: Duration) {
    if iteration >= 2 {
        samples.push(value);
    }
}

fn median(samples: &mut [Duration]) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn report(name: &str, nodes: usize, edges: usize, median: Duration) {
    println!(
        "{name} nodes={nodes} edges={edges} median_ms={:.3}",
        median.as_secs_f64() * 1_000.0
    );
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}
