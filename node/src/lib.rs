#![deny(unsafe_op_in_unsafe_fn)]

use napi::{Error, Result, Status};
use napi_derive::napi;
use serde::Deserialize;
use std::collections::BTreeSet;
use weavatrix_memory::{
    ContextCompiler, ContextRequest, EntityId, MemoryFact, MemoryNode, MemoryProjection,
    ProjectionClock, Timestamp, project_graph,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectionInput {
    nodes: Vec<MemoryNode>,
    facts: Vec<MemoryFact>,
    known_at: i64,
    source_position: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ContextInput {
    seeds: Vec<String>,
    valid_at: i64,
    known_at: i64,
    token_budget: usize,
    max_depth: usize,
    relations: Vec<String>,
    repositories: Vec<String>,
    branches: Vec<String>,
}

impl Default for ContextInput {
    fn default() -> Self {
        Self {
            seeds: Vec::new(),
            valid_at: 0,
            known_at: 0,
            token_budget: 0,
            max_depth: 2,
            relations: Vec::new(),
            repositories: Vec::new(),
            branches: Vec::new(),
        }
    }
}

#[napi]
pub struct NativeMemory {
    projection: MemoryProjection,
    node_count: u32,
    fact_count: u32,
}

#[napi]
impl NativeMemory {
    #[napi(constructor)]
    pub fn new(input_json: String) -> Result<Self> {
        let input: ProjectionInput = serde_json::from_str(&input_json).map_err(json_error)?;
        if let Some(fact) = input
            .facts
            .iter()
            .find(|fact| fact.confidence.basis_points() > 10_000)
        {
            return Err(Error::new(
                Status::InvalidArg,
                format!(
                    "fact {} confidence must be between 0 and 10,000 basis points",
                    fact.id
                ),
            ));
        }
        let node_count = u32::try_from(input.nodes.len()).map_err(capacity_error)?;
        let fact_count = u32::try_from(input.facts.len()).map_err(capacity_error)?;
        let projection = MemoryProjection::try_from_parts(
            input.nodes,
            input.facts,
            Timestamp::from_unix_micros(input.known_at),
            input.source_position,
        )
        .map_err(memory_error)?;
        Ok(Self {
            projection,
            node_count,
            fact_count,
        })
    }

    #[napi(getter)]
    pub const fn node_count(&self) -> u32 {
        self.node_count
    }

    #[napi(getter)]
    pub const fn fact_count(&self) -> u32 {
        self.fact_count
    }

    #[napi]
    pub fn view_json(&self, valid_at: f64, known_at: f64) -> Result<String> {
        let view = self.projection.view(clock(valid_at, known_at)?);
        serde_json::to_string(&view).map_err(json_error)
    }

    #[napi]
    pub fn graph_json(&self, valid_at: f64, known_at: f64) -> Result<String> {
        let view = self.projection.view(clock(valid_at, known_at)?);
        let graph = project_graph(&view).map_err(memory_error)?;
        serde_json::to_string(&graph).map_err(json_error)
    }

    #[napi]
    pub fn compile_context_json(&self, request_json: String) -> Result<String> {
        let input: ContextInput = serde_json::from_str(&request_json).map_err(json_error)?;
        let seeds = input
            .seeds
            .into_iter()
            .map(EntityId::new)
            .collect::<core::result::Result<Vec<_>, _>>()
            .map_err(memory_error)?;
        let mut request = ContextRequest::new(
            seeds,
            Timestamp::from_unix_micros(input.valid_at),
            Timestamp::from_unix_micros(input.known_at),
            input.token_budget,
        )
        .map_err(memory_error)?
        .with_max_depth(input.max_depth);
        request.relations = input.relations.into_iter().collect::<BTreeSet<_>>();
        request.repositories = input.repositories.into_iter().collect::<BTreeSet<_>>();
        request.branches = input.branches.into_iter().collect::<BTreeSet<_>>();
        let bundle = ContextCompiler::default()
            .compile(&self.projection, &request)
            .map_err(memory_error)?;
        serde_json::to_string(&serde_json::json!({
            "view": bundle.view,
            "graph": bundle.graph,
            "receipt": bundle.receipt,
        }))
        .map_err(json_error)
    }
}

fn clock(valid_at: f64, known_at: f64) -> Result<ProjectionClock> {
    Ok(ProjectionClock::new(
        timestamp(valid_at, "validAt")?,
        timestamp(known_at, "knownAt")?,
    ))
}

fn timestamp(value: f64, field: &str) -> Result<Timestamp> {
    if !value.is_finite()
        || value.fract() != 0.0
        || value.abs() > 9_007_199_254_740_991.0
        || value < i64::MIN as f64
        || value > i64::MAX as f64
    {
        return Err(Error::new(
            Status::InvalidArg,
            format!("{field} must be a safe integer number of Unix microseconds"),
        ));
    }
    Ok(Timestamp::from_unix_micros(value as i64))
}

fn json_error(error: serde_json::Error) -> Error {
    Error::new(Status::InvalidArg, error.to_string())
}

fn memory_error(error: impl core::fmt::Display) -> Error {
    Error::new(Status::InvalidArg, error.to_string())
}

fn capacity_error(error: impl core::fmt::Display) -> Error {
    Error::new(Status::GenericFailure, error.to_string())
}
