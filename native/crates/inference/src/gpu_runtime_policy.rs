//! Runtime budgeting arithmetic. Counts come from the pinned native simulator,
//! never from caller estimates. Padding is a conservative admission margin, not
//! a reservation or a promise that a driver allocation cannot fail.
use crate::gpu_policy::MemoryBudget;

pub(crate) const MIB: u64 = 1024 * 1024;
pub(crate) const PROFILE_VERSION: &str = "native-noalloc-counts-pad25-min64-reserve512-v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub model: u64,
    pub context: u64,
    pub compute: u64,
}

impl Counts {
    pub fn total(self) -> Option<u64> {
        self.model
            .checked_add(self.context)?
            .checked_add(self.compute)
    }

    pub fn within(self, caps: Self) -> bool {
        self.total().is_some()
            && self.model <= caps.model
            && self.context <= caps.context
            && self.compute <= caps.compute
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Budget {
    pub gpu: Counts,
    pub host: Counts,
    pub reserve: u64,
}

fn padded(bytes: u64) -> Option<u64> {
    bytes.checked_add(bytes.div_ceil(4).max(64 * MIB))
}

impl Budget {
    pub fn from_simulation(gpu: Counts, host: Counts) -> Option<Self> {
        // A pinned encoder can legitimately have zero KV memory. Do not invent
        // KV bytes: padding admits scratch variability, while model/compute must
        // actually exist on the explicitly selected device.
        if gpu.model == 0 || gpu.compute == 0 {
            return None;
        }
        let pad = |n: Counts| {
            Some(Counts {
                model: padded(n.model)?,
                context: padded(n.context)?,
                compute: padded(n.compute)?,
            })
        };
        let value = Self {
            gpu: pad(gpu)?,
            host: pad(host)?,
            reserve: 512 * MIB,
        };
        value.load_gpu_required()?;
        value.load_host_required()?;
        Some(value)
    }

    pub fn public_budget(self) -> MemoryBudget {
        MemoryBudget {
            model_bytes: self.gpu.model,
            context_bytes: self.gpu.context,
            workspace_bytes: self.gpu.compute,
            reserve_bytes: self.reserve,
        }
    }

    pub fn load_gpu_required(self) -> Option<u64> {
        self.gpu.total()?.checked_add(self.reserve)
    }

    pub fn load_host_required(self) -> Option<u64> {
        self.host.total()?.checked_add(768 * MIB)
    }

    /// Existing model allocations are already excluded from current free VRAM.
    pub fn context_gpu_required(self) -> Option<u64> {
        self.gpu
            .context
            .checked_add(self.gpu.compute)?
            .checked_add(self.reserve)
    }

    pub fn context_host_required(self) -> Option<u64> {
        self.host
            .context
            .checked_add(self.host.compute)?
            .checked_add(768 * MIB)
    }
}

/// Requested layer conversion must never saturate into a different policy.
pub(crate) fn valid_layers(layers: u32) -> bool {
    layers > 0 && i32::try_from(layers).is_ok()
}

/// A completed decode is local to one context, sequential and non-reusable.
pub(crate) fn next_execution(previous: u64, generation: u64, completed: u64) -> bool {
    previous.checked_add(1) == Some(generation) && completed > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_cannot_lower_native_estimate_and_zero_kv_is_valid() {
        let gpu = Counts {
            model: 1000,
            context: 0,
            compute: 100,
        };
        let b = Budget::from_simulation(gpu, Counts::default()).unwrap();
        assert!(gpu.within(b.gpu));
        assert_eq!(b.gpu.context, 64 * MIB);
        assert_eq!(
            b.load_gpu_required().unwrap() - b.context_gpu_required().unwrap(),
            b.gpu.model
        );
        assert!(
            !Counts {
                model: b.gpu.model + 1,
                ..gpu
            }
            .within(b.gpu)
        );
    }

    #[test]
    fn missing_simulation_and_overflow_fail_closed() {
        assert!(Budget::from_simulation(Counts::default(), Counts::default()).is_none());
        assert!(
            Budget::from_simulation(
                Counts {
                    model: u64::MAX,
                    context: 1,
                    compute: 1
                },
                Counts::default()
            )
            .is_none()
        );
        assert!(
            Budget::from_simulation(
                Counts {
                    model: 1,
                    context: 0,
                    compute: 0
                },
                Counts::default()
            )
            .is_none()
        );
        assert!(
            !Counts {
                model: u64::MAX,
                context: 1,
                compute: 0
            }
            .within(Counts {
                model: u64::MAX,
                context: 1,
                compute: 0
            })
        );
    }

    #[test]
    fn layers_are_exact_and_execution_cannot_be_stale_or_skipped() {
        assert!(!valid_layers(0));
        assert!(valid_layers(1));
        assert!(valid_layers(i32::MAX as u32));
        assert!(!valid_layers(u32::MAX));
        assert!(next_execution(0, 1, 1));
        assert!(next_execution(1, 2, 1));
        for (old, new, count) in [(0, 0, 1), (1, 1, 1), (1, 3, 1), (0, 1, 0), (u64::MAX, 0, 1)] {
            assert!(!next_execution(old, new, count));
        }
    }
}
