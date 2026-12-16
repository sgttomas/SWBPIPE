#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PressureLevel {
    Normal,
    Warning,
    Critical,
    Unknown,
}

/// A fresh reading of the bytes a running worker already holds resident (and
/// so no longer needs from the free queue); `None` if it cannot be measured or
/// the worker has been reaped. Called under the pool lock; must not take the
/// pool lock.
pub(crate) trait ResidencyProbe: Send + Sync + std::fmt::Debug {
    fn realized_bytes(&self) -> Option<u64>;
}

/// A typed resource refusal. Names are stable: the frontend renders them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ResourceRefusal {
    CapacityUnknown,
    HeadroomUnknown,
    HeadroomStale { age_ms: u64 },
    HeadroomInsufficient { required_bytes: u64, available_bytes: u64 },
    /// The host's pressure level could not be read.
    PressureUnknown,
    /// Pressure is `warning` or `critical`.
    PressureElevated { level: PressureLevel },
    PoolExhausted { requested_bytes: u64, reserved_bytes: u64, pool_bytes: u64 },
    BudgetExceedsPool { budget_bytes: u64, pool_bytes: u64 },
    PoolAboveCapacity { pool_bytes: u64, capacity_bytes: u64 },
    PoolAboveRecommendedUnacknowledged { pool_bytes: u64, recommended_bytes: u64 },
    IngressExceedsBudget { required_bytes: u64, budget_bytes: u64 },
    IngressInvalid { reason: String },
    QueueFull { queued: usize, limit: usize },
    RetentionFull { retained: usize, limit: usize },
    CustodyFull { delivered: usize, limit: usize },
    /// The solve needed a worker grant above the per-invocation budget.
    WorkerCapExceeded { cap_bytes: u64, requested_bytes: u64 },
    /// A running worker's growth was refused at its minimal need
    /// (`requested_bytes`, after the doubling step was also refused); the job ended.
    WorkerGrowthRefused { granted_bytes: u64, requested_bytes: u64, cause: Box<ResourceRefusal> },
    /// The worker's measured physical footprint (at a growth exchange or a
    /// poll), or its lifetime maximum (at the result), exceeded the
    /// per-invocation budget.
    WorkerFootprintExceeded { grant_bytes: u64, footprint_bytes: u64 },
    /// Running solve workers are at the process-count bound; the job waits.
    WorkerLimitReached { running: usize, limit: usize },
}

/// Why a re-sampling admission ([`MemoryPool::acquire_resampling`]) ended
/// without a lease.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResampleStop {
    /// The refusal that stands.
    Refused(ResourceRefusal),
    /// The caller was cancelled between attempts.
    Cancelled,
}
