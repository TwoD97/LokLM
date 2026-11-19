//! Retains core checked semantics; preparation cannot authorize SDK generation.
use crate::{
    Result, fail,
    policy::{self, Capability},
};
use loklm_core::{
    checked_answer,
    comparison_answer::{ComparisonPlan, ParsedAnswer},
    context_budget::ContextPlan,
    qa::Language,
    session::Ticket,
};
use zeroize::Zeroizing;

/// Borrows the immutable final context, preventing prompt/schema catalog drift.
/// Intentionally no Debug, Serialize or partial-output callback.
pub struct PreparedChecked<'a> {
    context: &'a ContextPlan,
    plan: &'a ComparisonPlan,
    language: Language,
    schema: Zeroizing<String>,
}

impl<'a> PreparedChecked<'a> {
    pub fn new(context: &'a ContextPlan, language: Language, ticket: &Ticket) -> Result<Self> {
        ticket.check()?;
        if !context.fits() || context.context_tokens() > 8192 {
            return Err(fail("Checked context does not fit the baseline window"));
        }
        let bundle = context
            .checked_bundle()
            .ok_or_else(|| fail("Checked bundle required"))?;
        let plan = bundle
            .comparison_plan()
            .ok_or_else(|| fail("Checked source catalog required"))?;
        if bundle.system_prompt() != checked_answer::system_prompt(language, plan.comparison_mode())
        {
            return Err(fail("Checked language differs from planned prompt"));
        }
        let schema = Zeroizing::new(
            serde_json::to_string(plan.json_schema())
                .map_err(|_| fail("Checked schema serialization failed"))?,
        );
        if schema.len() > 1_048_576 {
            return Err(fail("Checked schema exceeds bounds"));
        }
        ticket.check()?;
        Ok(Self {
            context,
            plan,
            language,
            schema,
        })
    }

    pub fn ordered_schema(&self) -> &str {
        &self.schema
    }

    pub fn admit_actual_tokens(&self, actual_prompt_tokens: usize, ticket: &Ticket) -> Result<()> {
        ticket.check()?;
        policy::admit_tokens(
            actual_prompt_tokens,
            self.context.max_tokens(),
            self.context.context_tokens(),
            loklm_core::qa::CONTEXT_PACK_MARGIN_TOKENS
                .max(self.context.context_tokens().div_ceil(10)),
        )
    }

    /// Explicit failure until a state-preserving checked engine is implemented.
    pub fn require_runtime_support(&self, ticket: &Ticket) -> Result<()> {
        policy::require_capability(Capability::CheckedBounded128, ticket)
    }

    /// Compatibility validation only, never proof of constrained generation.
    /// Raw envelope remains caller-owned and must be zeroized by the transport.
    pub fn validate_envelope(&self, raw: &str, ticket: &Ticket) -> Result<ParsedAnswer> {
        ticket.check()?;
        if raw.len() > 2_097_152 {
            return Err(fail("Checked envelope exceeds bounds"));
        }
        let parsed = self
            .plan
            .parse(
                raw,
                self.language,
                checked_answer::answer_char_limit(self.context.max_tokens() as f64),
            )
            .map_err(|_| fail("Generated answer failed checked source validation"))?;
        ticket.check()?;
        Ok(parsed)
    }
}
