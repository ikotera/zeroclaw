//! Post-turn skill learning shared by every turn entry point.
//!
//! After a successful turn the runtime may (1) create a skill from the
//! execution (`[skills.skill_creation]`) and (2) run the background review
//! fork that patches the skill library (`[skills.skill_improvement]`). The
//! CLI single-shot path (`agent::loop_::run`) runs both inline around printing
//! its answer; the gateway chat path builds a [`PostTurnSkillLearningJob`] and
//! spawns it after the reply has been sent. Both go through the functions
//! below, so the gates and behaviour cannot drift apart.

use std::sync::Arc;

use zeroclaw_config::schema::Config;
use zeroclaw_providers::{ChatMessage, ModelProvider};

use crate::observability::Observer;

/// At most one background learning run per process. Each run issues several
/// model calls; a busy gateway must not stack them (with a subprocess-backed
/// provider every call is a child process). A turn that finds the slot taken
/// is skipped rather than queued: the review is a best-effort backstop.
static BACKGROUND_LEARNING_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

/// Create a skill from a successful multi-step turn when
/// `[skills.skill_creation] enabled`. `history` is the turn's transcript; the
/// tool calls are re-extracted from it.
#[allow(clippy::too_many_arguments)]
pub async fn create_skill_from_turn(
    config: &Config,
    agent_alias: &str,
    user_message: &str,
    history: &[ChatMessage],
    final_response: &str,
    provider: &dyn ModelProvider,
    provider_name: &str,
    model_name: &str,
) {
    if !config.skills.skill_creation.enabled {
        return;
    }
    let tool_calls = crate::skills::creator::extract_tool_calls_from_history(history);
    if tool_calls.len() < 2 {
        return;
    }
    let creator = crate::skills::creator::SkillCreator::new(
        config.agent_workspace_dir(agent_alias),
        config.skills.skill_creation.clone(),
    );
    // Opt-in reflection synthesizes a `SKILL.md` from a bounded slice of the
    // execution; it falls back to `SKILL.toml` internally when the provider
    // call or its output is unusable. Default path stays the deterministic
    // generator.
    let creation_result = if config.skills.skill_creation.reflection_enabled {
        creator
            .create_from_execution_reflected(
                user_message,
                &tool_calls,
                final_response,
                None,
                provider_name,
                provider,
                model_name,
            )
            .await
    } else {
        creator
            .create_from_execution(user_message, &tool_calls, None)
            .await
    };
    match creation_result {
        Ok(Some(slug)) => {
            ::zeroclaw_log::record!(
                INFO,
                ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Register)
                    .with_category(::zeroclaw_log::EventCategory::Agent)
                    .with_attrs(::serde_json::json!({"slug": slug})),
                "Auto-created skill from execution"
            );
        }
        Ok(None) => {
            ::zeroclaw_log::record!(
                DEBUG,
                ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Skip)
                    .with_category(::zeroclaw_log::EventCategory::Agent),
                "Skill creation skipped (duplicate or disabled)"
            );
        }
        Err(e) => ::zeroclaw_log::record!(
            WARN,
            ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Fail)
                .with_category(::zeroclaw_log::EventCategory::Agent)
                .with_outcome(::zeroclaw_log::EventOutcome::Failure)
                .with_attrs(::serde_json::json!({"error": format!("{}", e)})),
            "Skill creation failed"
        ),
    }
}

/// Run the background skill-review fork over a finished turn when
/// `[skills.skill_improvement] enabled` and the turn crossed the tool-round
/// threshold. `history` is what the fork reviews and what the threshold is
/// counted on, so callers pass the turn's own transcript (system prompt plus
/// this turn's messages), not a whole multi-turn session.
#[allow(clippy::too_many_arguments)]
pub async fn review_skills_after_turn(
    config: &Config,
    agent_alias: &str,
    history: Vec<ChatMessage>,
    provider: &dyn ModelProvider,
    provider_name: &str,
    model_name: &str,
    temperature: Option<f64>,
    observer: &dyn Observer,
    max_tool_result_chars: usize,
    context_token_budget: usize,
    capability_binding: Option<&crate::composition::BoundCapabilities>,
) {
    if !config.skills.skill_improvement.enabled {
        return;
    }
    let failed_slugs: Vec<String> =
        crate::skills::improver::extract_skill_executions_from_history(&history)
            .into_iter()
            .filter_map(|(slug, ok)| if ok { None } else { Some(slug) })
            .collect();
    crate::skills::review::maybe_run_skill_review(
        Some(config),
        config.agent_workspace_dir(agent_alias),
        config.skills.skill_improvement.clone(),
        config.skills.allow_scripts,
        history,
        failed_slugs,
        provider,
        provider_name,
        model_name,
        temperature,
        observer,
        &config.multimodal,
        &config.pacing,
        max_tool_result_chars,
        context_token_budget,
        None,
        Some(agent_alias),
        capability_binding,
    )
    .await;
}

/// Owned post-turn learning work, built by a transport after a successful
/// turn and run in the background so the reply is never delayed by it.
pub struct PostTurnSkillLearningJob {
    pub config: Arc<Config>,
    pub agent_alias: String,
    pub user_message: String,
    pub final_response: String,
    /// The turn's transcript: system prompt plus this turn's messages.
    pub history: Vec<ChatMessage>,
    /// A provider handle owned by the job, built for the route that served
    /// the turn (the session keeps its own).
    pub provider: Box<dyn ModelProvider>,
    pub provider_name: String,
    pub model_name: String,
    pub temperature: Option<f64>,
    pub observer: Arc<dyn Observer>,
    pub max_tool_result_chars: usize,
    pub context_token_budget: usize,
}

impl PostTurnSkillLearningJob {
    /// True when either post-turn learning step is enabled in `config`.
    pub fn wanted(config: &Config) -> bool {
        config.skills.skill_creation.enabled || config.skills.skill_improvement.enabled
    }

    /// Create a skill and run the review for the finished turn, unless another
    /// background learning run is already in progress in this process.
    pub async fn run(self) {
        let Ok(_slot) = BACKGROUND_LEARNING_SLOT.try_acquire() else {
            ::zeroclaw_log::record!(
                INFO,
                ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Skip)
                    .with_category(::zeroclaw_log::EventCategory::Agent)
                    .with_attrs(::serde_json::json!({"agent_alias": self.agent_alias})),
                "Post-turn skill learning skipped: another run is in progress"
            );
            return;
        };
        let cost_tracking_context = crate::agent::cost::tool_loop_cost_tracking_context_for_agent(
            &self.config,
            &self.agent_alias,
        );
        crate::agent::cost::TOOL_LOOP_COST_TRACKING_CONTEXT
            .scope(cost_tracking_context, async {
                create_skill_from_turn(
                    &self.config,
                    &self.agent_alias,
                    &self.user_message,
                    &self.history,
                    &self.final_response,
                    self.provider.as_ref(),
                    &self.provider_name,
                    &self.model_name,
                )
                .await;
                review_skills_after_turn(
                    &self.config,
                    &self.agent_alias,
                    self.history.clone(),
                    self.provider.as_ref(),
                    &self.provider_name,
                    &self.model_name,
                    self.temperature,
                    self.observer.as_ref(),
                    self.max_tool_result_chars,
                    self.context_token_budget,
                    None,
                )
                .await;
            })
            .await;
    }
}
