//! Provider-only build. No bundled model can be constructed, even if a
//! caller supplies a device. Keep the desktop provider paths type checked.
use crate::ModelKind;
use crate::gpu_policy::DeviceId;
use loklm_core::{
    Error, Result, comparison_answer::ParsedAnswer, context_budget::ContextPlan, qa::Language,
    session::Ticket,
};
use std::path::Path;
use zeroize::Zeroizing;

pub struct GpuLoadRequest {
    pub device: DeviceId,
    pub requested_layers: u32,
}

pub struct QuizGeneration {
    pub unit: loklm_core::quiz::UnitResult,
    pub prompt_tokens: usize,
    pub output_tokens: usize,
}

pub struct CheckedGeneration {
    pub parsed: ParsedAnswer,
}

pub enum Model {}

impl Model {
    pub fn prepare_on_gpu(
        _: &Path,
        _: ModelKind,
        _: GpuLoadRequest,
        ticket: &Ticket,
    ) -> Result<crate::PendingGpuLoad> {
        ticket.check()?;
        Err(Error::Invalid(
            "Bundled inference requires the llama engine".into(),
        ))
    }

    pub fn load_on_gpu(_: &Path, _: ModelKind, _: GpuLoadRequest, ticket: &Ticket) -> Result<Self> {
        ticket.check()?;
        Err(Error::Invalid(
            "Bundled inference requires the llama engine".into(),
        ))
    }
    pub fn embedding_fingerprint(&self, _: bool) -> Result<String> {
        match *self {}
    }
    pub fn embed(&self, _: &str, _: bool, _: bool, _: &Ticket) -> Result<Vec<f32>> {
        match *self {}
    }
    pub fn rerank(&self, _: &str, _: &[String], _: &Ticket) -> Result<Vec<f64>> {
        match *self {}
    }
    pub fn generate_checked(
        &self,
        _: &ContextPlan,
        _: Language,
        _: &Ticket,
    ) -> Result<CheckedGeneration> {
        match *self {}
    }
    pub fn generate_with_context(
        &self,
        _: &str,
        _: &str,
        _: usize,
        _: usize,
        _: &Ticket,
        _: impl FnMut(&str) -> Result<()>,
    ) -> Result<String> {
        match *self {}
    }
    pub fn generate_assessment(
        &self,
        _: &loklm_core::evidence_assessment::Plan<'_>,
        _: &Ticket,
    ) -> Result<Zeroizing<String>> {
        match *self {}
    }
    pub fn generate_rewrite(
        &self,
        _: &str,
        _: &str,
        _: usize,
        _: &Ticket,
    ) -> Result<String> {
        match *self {}
    }
    pub fn generate_session_utility(
        &self,
        _: &str,
        _: &str,
        _: usize,
        _: &Ticket,
    ) -> Result<String> {
        match *self {}
    }
    pub fn generate_translation(&self, _: &str, _: &str, _: usize, _: &Ticket) -> Result<String> {
        match *self {}
    }
    pub fn generate_quiz(
        &self,
        _: Language,
        _: &loklm_core::quiz::Unit,
        _: &[String],
        _: &Ticket,
    ) -> Result<Option<QuizGeneration>> {
        match *self {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu_policy::GpuBackend;
    use loklm_core::session::Sessions;

    #[test]
    fn disabled_engine_rejects_load_and_preserves_cancellation() {
        let sessions = Sessions::default();
        sessions.publish(sessions.epoch()).unwrap();
        let ticket = sessions.ticket().unwrap();
        let load = || {
            Model::load_on_gpu(
                Path::new("unused"),
                ModelKind::Qwen4B,
                GpuLoadRequest {
                    device: DeviceId {
                        backend: GpuBackend::Cuda,
                        ordinal: 0,
                    },
                    requested_layers: 1,
                },
                &ticket,
            )
        };
        assert!(
            matches!(load(), Err(Error::Invalid(message)) if message.contains("requires the llama engine"))
        );
        ticket.cancel();
        assert!(matches!(load(), Err(Error::Revoked)));
    }
}
