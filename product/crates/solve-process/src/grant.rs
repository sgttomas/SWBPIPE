//! Reservations are held by the application. The process can only ask to grow its own grant.
use serde::Serialize;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PressureLevel {
    Normal,
    Warning,
    Critical,
    Unknown,
}

/// A fresh reading of the bytes a running worker already holds resident (and
/// so no longer needs from the free queue); `None` if it cannot be measured or
/// the worker has been reaped. Called under the pool lock; must not take the
/// pool lock.
pub trait ResidencyProbe: Send + Sync + std::fmt::Debug {
    fn realized_bytes(&self) -> Option<u64>;
}

/// A typed resource refusal. Names are stable: the frontend renders them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResourceRefusal {
    CapacityUnknown,
    HeadroomUnknown,
    HeadroomStale {
        age_ms: u64,
    },
    HeadroomInsufficient {
        required_bytes: u64,
        available_bytes: u64,
    },
    /// The host's pressure level could not be read.
    PressureUnknown,
    /// Pressure is `warning` or `critical`.
    PressureElevated {
        level: PressureLevel,
    },
    PoolExhausted {
        requested_bytes: u64,
        reserved_bytes: u64,
        pool_bytes: u64,
    },
    BudgetExceedsPool {
        budget_bytes: u64,
        pool_bytes: u64,
    },
    PoolAboveCapacity {
        pool_bytes: u64,
        capacity_bytes: u64,
    },
    PoolAboveRecommendedUnacknowledged {
        pool_bytes: u64,
        recommended_bytes: u64,
    },
    IngressExceedsBudget {
        required_bytes: u64,
        budget_bytes: u64,
    },
    IngressInvalid {
        reason: String,
    },
    QueueFull {
        queued: usize,
        limit: usize,
    },
    RetentionFull {
        retained: usize,
        limit: usize,
    },
    CustodyFull {
        delivered: usize,
        limit: usize,
    },
    /// The solve needed a worker grant above the per-invocation budget.
    WorkerCapExceeded {
        cap_bytes: u64,
        requested_bytes: u64,
    },
    /// A running worker's growth was refused at its minimal need
    /// (`requested_bytes`, after the doubling step was also refused); the job ended.
    WorkerGrowthRefused {
        granted_bytes: u64,
        requested_bytes: u64,
        cause: Box<ResourceRefusal>,
    },
    /// The worker's measured physical footprint (at a growth exchange or a
    /// poll), or its lifetime maximum (at the result), exceeded the
    /// per-invocation budget.
    WorkerFootprintExceeded {
        grant_bytes: u64,
        footprint_bytes: u64,
    },
    /// Running solve workers are at the process-count bound; the job waits.
    WorkerLimitReached {
        running: usize,
        limit: usize,
    },
}

/// Why a re-sampling admission (the application pool) ended
/// without a lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResampleStop {
    /// The refusal that stands.
    Refused(ResourceRefusal),
    /// The caller was cancelled between attempts.
    Cancelled,
}

pub trait Grant: Sized {
    fn bytes(&self) -> u64;
    fn set_residency_probe(&mut self, probe: Option<Arc<dyn ResidencyProbe>>);
    fn grow_resampling_with(
        &mut self,
        targets: &mut dyn FnMut() -> Vec<u64>,
        waiting: &mut dyn FnMut(),
        stop: &mut dyn FnMut() -> bool,
    ) -> Result<u64, ResampleStop>;
    fn reserve_result(
        &self,
        bytes: u64,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self, ResampleStop>;
    fn received(&mut self);
}
