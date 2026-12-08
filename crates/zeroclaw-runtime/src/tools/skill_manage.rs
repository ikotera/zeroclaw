//! Skill management tools for the background review fork and, when
//! `[skills.skill_improvement] in_conversation` is on, the main conversation.

use anyhow::{Context, Result, bail};
use async_trait::async_trait;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use zeroclaw_api::tool::{Tool, ToolOutput, ToolResult};

/// Registry name of [`SkillManageTool`]. The system prompt's skill-curation
/// guidance is keyed on this name being callable.
pub const SKILL_MANAGE_TOOL_NAME: &str = "skill_manage";
const ARCHIVE_DIRNAME: &str = ".archive";
/// Previous `SKILL.md` versions (and overwritten support files) are kept under
/// `<skills>/.history/<slug>/` so every mutation can be undone.
const HISTORY_DIRNAME: &str = ".history";
/// Versions kept per skill; the oldest are pruned beyond this.
const MAX_HISTORY_VERSIONS: usize = 20;
/// Suffix of a saved `SKILL.md` version inside the history folder.
const SKILL_MD_VERSION_SUFFIX: &str = ".SKILL.md";
const MAX_SLUG_LEN: usize = 64;
const ALLOWED_FILE_PREFIXES: &[&str] = &["references/", "templates/", "scripts/"];
const MAX_FILE_BYTES: usize = 256 * 1024;
const BODY_PREVIEW_CHARS: usize = 2_000;

fn skills_root(workspace_dir: &Path) -> PathBuf {
    workspace_dir.join("skills")
}

fn resolve_skill_dir(workspace_dir: &Path, slug: &str) -> Result<PathBuf> {
    if slug.is_empty()
        || slug.contains("..")
        || slug.contains('/')
        || slug.contains('\\')
        || slug.starts_with('.')
    {
        bail!("Invalid skill slug: {slug}");
    }
    Ok(skills_root(workspace_dir).join(slug))
}

fn safe_skill_dir(workspace_dir: &Path, slug: &str) -> Result<(PathBuf, PathBuf)> {
    let skill_dir = resolve_skill_dir(workspace_dir, slug)?;
    if !skill_dir.exists() {
        bail!("Skill '{slug}' not found");
    }
    // Reject the slug directory itself if it is a symlink. Without this check,
    // `canonicalize` below would resolve through the symlink and the
    // `starts_with` check would still pass (both sides resolve to the target).
    if skill_dir
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
    {
        bail!("Skill '{slug}' directory is a symlink — refusing");
    }
    let skills_root_path = skills_root(workspace_dir);
    let canonical_skills_root = skills_root_path
        .canonicalize()
        .with_context(|| format!("failed to canonicalize {}", skills_root_path.display()))?;
    let canonical_skill_dir = skill_dir
        .canonicalize()
        .with_context(|| format!("failed to canonicalize skill '{slug}'"))?;
    if !canonical_skill_dir.starts_with(&canonical_skills_root) {
        bail!("Skill '{slug}' escapes canonical skills root");
    }
    Ok((canonical_skills_root, canonical_skill_dir))
}

/// Read-only: list installed skills.
pub struct SkillsListTool {
    workspace_dir: PathBuf,
}

impl SkillsListTool {
    pub fn new(workspace_dir: PathBuf) -> Self {
        Self { workspace_dir }
    }
}

#[async_trait]
impl Tool for SkillsListTool {
    fn name(&self) -> &str {
        "skills_list"
    }

    fn description(&self) -> &str {
        "List installed skills with their name, version, and one-line description. \
         Read-only. Use before `skill_view` or `skill_manage` to find candidate \
         slugs."
    }

    fn parameters_schema(&self) -> Value {
        json!({ "type": "object", "properties": {}, "additionalProperties": false })
    }

    async fn execute(&self, _args: Value) -> Result<ToolResult> {
        let root = skills_root(&self.workspace_dir);
        let entries = match list_skill_entries(&root).await {
            Ok(e) => e,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    output: ToolOutput::default(),
                    error: Some(format!("Failed to read skills directory: {e}")),
                });
            }
        };

        if entries.is_empty() {
            return Ok(ToolResult {
                success: true,
                output: "0 installed skills.".to_string().into(),
                error: None,
            });
        }

        let mut out = format!("{} installed skills:\n\n", entries.len());
        for (slug, name, description, version) in entries {
            let display_name = if name.is_empty() { &slug } else { &name };
            out.push_str(&format!("- {display_name} v{version} ({slug})\n"));
            if !description.is_empty() {
                out.push_str(&format!("    {description}\n"));
            }
        }
        Ok(ToolResult {
            success: true,
            output: out.into(),
            error: None,
        })
    }
}

/// Reads SKILL.md front-matter via the same lightweight parser the loader uses
/// (top-level `key: value` pairs only — no nested mappings).
async fn list_skill_entries(
    skills_dir: &Path,
) -> std::io::Result<Vec<(String, String, String, String)>> {
    let mut rd = match tokio::fs::read_dir(skills_dir).await {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };

    let mut out = Vec::new();
    while let Some(entry) = rd.next_entry().await? {
        let slug = entry.file_name().to_string_lossy().into_owned();
        if slug.starts_with('.') {
            continue;
        }
        if !entry.file_type().await?.is_dir() {
            continue;
        }
        let md_path = entry.path().join("SKILL.md");
        let Ok(content) = tokio::fs::read_to_string(&md_path).await else {
            continue;
        };
        let Some((front, _)) = split_front_matter(&content) else {
            continue;
        };
        let name = front_value(&front, "name").unwrap_or_default();
        let description = front_value(&front, "description").unwrap_or_default();
        let version = front_value(&front, "version").unwrap_or_else(|| "0.0.0".to_string());
        out.push((slug, name, description, version));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Read-only: view a single skill's SKILL.md front-matter + body preview + support files.
pub struct SkillViewTool {
    workspace_dir: PathBuf,
}

impl SkillViewTool {
    pub fn new(workspace_dir: PathBuf) -> Self {
        Self { workspace_dir }
    }
}

#[async_trait]
impl Tool for SkillViewTool {
    fn name(&self) -> &str {
        "skill_view"
    }

    fn description(&self) -> &str {
        "Read a single skill's SKILL.md content (YAML front-matter + body \
         preview) plus the names of its support files under references/, \
         templates/, scripts/. Use this before deciding whether to patch the \
         skill or add a support file."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "slug": {
                    "type": "string",
                    "description": "Skill slug (directory name under workspace/skills/)."
                }
            },
            "required": ["slug"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let slug = args
            .get("slug")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("missing `slug` argument"))?;

        let canonical_skill_dir = match safe_skill_dir(&self.workspace_dir, slug) {
            Ok((_, dir)) => dir,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    output: ToolOutput::default(),
                    error: Some(e.to_string()),
                });
            }
        };

        let md_path = canonical_skill_dir.join("SKILL.md");
        let md = match tokio::fs::read_to_string(&md_path).await {
            Ok(s) => s,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    output: ToolOutput::default(),
                    error: Some(format!("Skill '{slug}' not found: {e}")),
                });
            }
        };

        let (front, body) = split_front_matter(&md).unwrap_or((String::new(), md.clone()));
        let support_files = collect_support_files(&canonical_skill_dir).await;

        let mut output = format!("# Skill '{slug}'\n\n## Front-matter\n\n```yaml\n{front}\n```\n");
        if !body.trim().is_empty() {
            let truncated = if body.len() > BODY_PREVIEW_CHARS {
                let end = body.floor_char_boundary(BODY_PREVIEW_CHARS);
                format!(
                    "{}…\n[truncated; full body is {} bytes]",
                    &body[..end],
                    body.len()
                )
            } else {
                body
            };
            output.push_str(&format!("\n## Body (Markdown)\n\n{truncated}\n"));
        }
        if !support_files.is_empty() {
            output.push_str("\n## Support files\n");
            for path in &support_files {
                output.push_str(&format!("- {path}\n"));
            }
        }

        Ok(ToolResult {
            success: true,
            output: output.into(),
            error: None,
        })
    }
}

async fn collect_support_files(skill_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for sub in ["references", "templates", "scripts"] {
        let dir = skill_dir.join(sub);
        let mut rd = match tokio::fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        while let Ok(Some(entry)) = rd.next_entry().await {
            let name = entry.file_name().to_string_lossy().into_owned();
            out.push(format!("{sub}/{name}"));
        }
    }
    out.sort();
    out
}

/// Who drives a [`SkillManageTool`]. The background review fork is rate
/// limited per skill (`cooldown_secs`); the conversation agent edits a skill
/// because the user or the task in front of it asked for it, so it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillManageOrigin {
    /// The post-turn review fork (`skills::review`).
    Review,
    /// The main conversation (`[skills.skill_improvement] in_conversation`).
    Conversation,
}

/// Mutating: create or patch a SKILL.md, write a support file, archive a
/// skill, or restore a previous SKILL.md version. Writes stay under
/// `<workspace>/skills/`; every overwrite first saves the previous version
/// under `<workspace>/skills/.history/<slug>/`.
pub struct SkillManageTool {
    workspace_dir: PathBuf,
    config: zeroclaw_config::schema::SkillImprovementConfig,
    /// Mirrors `config.skills.allow_scripts` so post-mutation audit applies
    /// the same script policy that the loader/installer enforces.
    allow_scripts: bool,
    origin: SkillManageOrigin,
}

impl SkillManageTool {
    /// The review fork's tool: patches respect the per-skill cooldown.
    pub fn new(
        workspace_dir: PathBuf,
        config: zeroclaw_config::schema::SkillImprovementConfig,
        allow_scripts: bool,
    ) -> Self {
        Self {
            workspace_dir,
            config,
            allow_scripts,
            origin: SkillManageOrigin::Review,
        }
    }

    /// The conversation agent's tool: same paths, validation, audit and
    /// version history as the review fork, without the review cooldown.
    pub fn for_conversation(
        workspace_dir: PathBuf,
        config: zeroclaw_config::schema::SkillImprovementConfig,
        allow_scripts: bool,
    ) -> Self {
        Self {
            origin: SkillManageOrigin::Conversation,
            ..Self::new(workspace_dir, config, allow_scripts)
        }
    }
}

#[async_trait]
impl Tool for SkillManageTool {
    fn name(&self) -> &str {
        SKILL_MANAGE_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Create or update skills: reusable procedures for recurring tasks, \
         stored as skills/<slug>/SKILL.md. Actions: `create` (new skill; \
         `content` is the full SKILL.md with YAML front-matter whose `name` \
         equals the slug and a one-line `description`), `patch` (change \
         SKILL.md: prefer a targeted edit with `old_string` + `new_string`; \
         or pass the full new file as `content`), `write_file` (add a file \
         under references/, templates/, or scripts/), `archive` (move the \
         skill to .archive/), `restore` (undo: bring back the previous \
         SKILL.md version, or the named `version`). Every overwrite keeps the \
         previous version under skills/.history/<slug>/. Slugs are short \
         lowercase kebab-case names for the class of task, not for one \
         request. Never put secrets, credentials or personal data in a skill."
    }

    fn parameters_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["create", "patch", "write_file", "archive", "restore"],
                    "description": "Which mutation to perform."
                },
                "slug": {
                    "type": "string",
                    "description": "Skill slug (kebab-case directory name under skills/)."
                },
                "content": {
                    "type": "string",
                    "description": "For `create`, or a full rewrite with `patch`: the whole SKILL.md (YAML front-matter + Markdown). For `write_file`: file contents."
                },
                "old_string": {
                    "type": "string",
                    "description": "For a targeted `patch`: exact text in SKILL.md to replace. Must match once unless `replace_all` is true."
                },
                "new_string": {
                    "type": "string",
                    "description": "For a targeted `patch`: replacement text (empty deletes the match)."
                },
                "replace_all": {
                    "type": "boolean",
                    "description": "For a targeted `patch`: replace every occurrence of `old_string`."
                },
                "version": {
                    "type": "string",
                    "description": "For `restore` only: a saved version file name from skills/.history/<slug>/. Default: the most recent one."
                },
                "file_path": {
                    "type": "string",
                    "description": "For `write_file` only: relative path starting with `references/`, `templates/`, or `scripts/`."
                },
                "reason": {
                    "type": "string",
                    "description": "Short human-readable reason recorded in the skill's audit trail."
                }
            },
            "required": ["action", "slug"],
            "additionalProperties": false
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResult> {
        let action = args
            .get("action")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("missing `action` argument"))?;
        let slug = args
            .get("slug")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("missing `slug` argument"))?;

        match action {
            "create" => self.create(slug, &args).await,
            "patch" => self.patch(slug, &args).await,
            "write_file" => self.write_file(slug, &args).await,
            "archive" => self.archive(slug).await,
            "restore" => self.restore(slug, &args).await,
            other => Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "Unknown action '{other}'. Valid: create, patch, write_file, archive, restore"
                )),
            }),
        }
    }
}

impl SkillManageTool {
    async fn post_mutation_audit(
        &self,
        slug: &str,
        canonical_skill_dir: &Path,
        md_path: &Path,
        pre_snapshot: Option<String>,
        _unused: Option<()>,
    ) -> std::result::Result<(), String> {
        // Lightweight YAML-front-matter validation first (cheap, narrow). The
        // full audit below catches the broader issues (symlinks introduced into
        // the dir, oversized files, script files when scripts are disabled).
        if let Ok(written) = tokio::fs::read_to_string(md_path).await
            && let Err(e) = crate::skills::improver::validate_skill_content(&written)
        {
            restore_snapshot(md_path, pre_snapshot.as_deref()).await;
            return Err(format!(
                "Patch wrote but front-matter is invalid (rolled back): {e}"
            ));
        }

        let report = match crate::skills::audit::audit_skill_directory_with_options(
            canonical_skill_dir,
            crate::skills::audit::SkillAuditOptions {
                allow_scripts: self.allow_scripts,
            },
        ) {
            Ok(r) => r,
            Err(e) => {
                restore_snapshot(md_path, pre_snapshot.as_deref()).await;
                ::zeroclaw_log::record!(
                    WARN,
                    ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Note)
                        .with_outcome(::zeroclaw_log::EventOutcome::Unknown)
                        .with_attrs(::serde_json::json!({"slug": slug, "error": format!("{e}")})),
                    "Post-patch audit errored"
                );
                return Err(format!("Patch wrote but audit errored (rolled back): {e}"));
            }
        };
        if !report.is_clean() {
            restore_snapshot(md_path, pre_snapshot.as_deref()).await;
            return Err(format!(
                "Patch wrote but skill failed audit (rolled back): {}",
                report.summary()
            ));
        }
        Ok(())
    }

    async fn patch(&self, slug: &str, args: &Value) -> Result<ToolResult> {
        let (canonical_skills_root, canonical_skill_dir) =
            match safe_skill_dir(&self.workspace_dir, slug) {
                Ok(pair) => pair,
                Err(e) => {
                    return Ok(ToolResult {
                        success: false,
                        output: ToolOutput::default(),
                        error: Some(e.to_string()),
                    });
                }
            };
        let md_path = canonical_skill_dir.join("SKILL.md");
        if !md_path.exists() {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!("Skill '{slug}' not found (no SKILL.md)")),
            });
        }
        // Reject symlinks — the patch target must be a regular file.
        if md_path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "SKILL.md for '{slug}' is a symlink — refusing patch"
                )),
            });
        }
        // Snapshot the original SKILL.md: the base of a targeted edit, the
        // saved previous version, and the rollback if the audit rejects the
        // result.
        let pre_snapshot = tokio::fs::read_to_string(&md_path).await.ok();
        let content = match (
            args.get("old_string").and_then(|v| v.as_str()),
            pre_snapshot.as_deref(),
        ) {
            (Some(old), Some(current)) => {
                let new = args
                    .get("new_string")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let replace_all = args
                    .get("replace_all")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                match targeted_edit(current, old, new, replace_all) {
                    Ok(edited) => edited,
                    Err(e) => {
                        return Ok(ToolResult {
                            success: false,
                            output: ToolOutput::default(),
                            error: Some(e),
                        });
                    }
                }
            }
            (Some(_), None) => {
                return Ok(ToolResult {
                    success: false,
                    output: ToolOutput::default(),
                    error: Some(format!("Skill '{slug}' SKILL.md is unreadable")),
                });
            }
            (None, _) => args
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    anyhow::Error::msg("`patch` requires `old_string` + `new_string` or `content`")
                })?
                .to_string(),
        };
        let content = content.as_str();
        if content.len() > MAX_FILE_BYTES {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "patch content exceeds {MAX_FILE_BYTES} bytes ({} given)",
                    content.len()
                )),
            });
        }
        let reason = args
            .get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or("Skill review");

        if !self.config.enabled {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("Skill improvement is disabled (enabled: false)".to_string()),
            });
        }

        let mut improver = crate::skills::improver::SkillImprover::new(
            self.workspace_dir.clone(),
            self.config.clone(),
        );
        if self.origin == SkillManageOrigin::Review && !improver.should_improve_skill(slug) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!("Skill '{slug}' is on cooldown — try again later")),
            });
        }

        let saved = match &pre_snapshot {
            Some(previous) => {
                match save_version(
                    &canonical_skills_root,
                    slug,
                    "SKILL.md",
                    previous.as_bytes(),
                )
                .await
                {
                    Ok(name) => Some(name),
                    Err(e) => {
                        return Ok(ToolResult {
                            success: false,
                            output: ToolOutput::default(),
                            error: Some(format!(
                                "Could not save the previous version (nothing changed): {e}"
                            )),
                        });
                    }
                }
            }
            None => None,
        };

        match improver.improve_skill(slug, content, reason).await {
            Ok(_) => {
                // Run the same audit the loader/installer enforces. Mutation
                // success must mean the resulting skill tree would still pass
                // install/load audit under the active `allow_scripts` policy.
                if let Err(err) = self
                    .post_mutation_audit(slug, &canonical_skill_dir, &md_path, pre_snapshot, None)
                    .await
                {
                    return Ok(ToolResult {
                        success: false,
                        output: ToolOutput::default(),
                        error: Some(err),
                    });
                }
                Ok(ToolResult {
                    success: true,
                    output: format!(
                        "Patched skill '{slug}'.{}",
                        saved
                            .map(|name| format!(
                                " Previous version saved as {HISTORY_DIRNAME}/{slug}/{name} (undo with action `restore`)."
                            ))
                            .unwrap_or_default()
                    )
                    .into(),
                    error: None,
                })
            }
            Err(e) => Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!("Patch failed: {e}")),
            }),
        }
    }

    async fn write_file(&self, slug: &str, args: &Value) -> Result<ToolResult> {
        let (canonical_skills_root, canonical_skill_dir) =
            match safe_skill_dir(&self.workspace_dir, slug) {
                Ok(pair) => pair,
                Err(e) => {
                    return Ok(ToolResult {
                        success: false,
                        output: ToolOutput::default(),
                        error: Some(e.to_string()),
                    });
                }
            };
        let file_path = args
            .get("file_path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("`write_file` requires `file_path`"))?;
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("`write_file` requires `content`"))?;

        if !ALLOWED_FILE_PREFIXES
            .iter()
            .any(|prefix| file_path.starts_with(prefix))
        {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "file_path must start with one of: {}",
                    ALLOWED_FILE_PREFIXES.join(", ")
                )),
            });
        }
        if file_path.contains("..") || file_path.contains('\0') {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("file_path contains forbidden segment".to_string()),
            });
        }
        if content.len() > MAX_FILE_BYTES {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "content exceeds {MAX_FILE_BYTES} bytes ({} given)",
                    content.len()
                )),
            });
        }

        let target = canonical_skill_dir.join(file_path);
        if let Some(parent) = target.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        // Verify target parent stays under canonical skill dir. The skill dir
        // itself is already canonical (and non-symlinked) from `safe_skill_dir`.
        let canonical_target_parent = target
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_else(|| canonical_skill_dir.clone());
        if !canonical_target_parent.starts_with(&canonical_skill_dir) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("file_path escapes skill directory".to_string()),
            });
        }

        // Reject symlinks — writes must land on a regular file, not follow a
        // symlink to an arbitrary location.
        if target.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("target path is a symlink — refusing write".to_string()),
            });
        }

        // Snapshot for rollback: capture pre-existing content if file existed,
        // otherwise remember that it didn't so we can delete on audit failure.
        let pre_snapshot = if target.exists() {
            tokio::fs::read(&target).await.ok()
        } else {
            None
        };
        let target_existed = target.exists();
        if let Some(previous) = pre_snapshot.as_deref()
            && let Err(e) = save_version(&canonical_skills_root, slug, file_path, previous).await
        {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "Could not save the previous version (nothing changed): {e}"
                )),
            });
        }

        tokio::fs::write(&target, content.as_bytes()).await?;

        // Post-mutation install/load audit under the active script policy.
        let report = match crate::skills::audit::audit_skill_directory_with_options(
            &canonical_skill_dir,
            crate::skills::audit::SkillAuditOptions {
                allow_scripts: self.allow_scripts,
            },
        ) {
            Ok(r) => r,
            Err(e) => {
                rollback_write(&target, pre_snapshot.as_deref(), target_existed).await;
                return Ok(ToolResult {
                    success: false,
                    output: ToolOutput::default(),
                    error: Some(format!("Post-write audit errored: {e}")),
                });
            }
        };
        if !report.is_clean() {
            rollback_write(&target, pre_snapshot.as_deref(), target_existed).await;
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "Wrote {file_path} but skill failed audit (rolled back): {}",
                    report.summary()
                )),
            });
        }
        Ok(ToolResult {
            success: true,
            output: format!("Wrote {file_path} for skill '{slug}'.").into(),
            error: None,
        })
    }

    async fn archive(&self, slug: &str) -> Result<ToolResult> {
        let (canonical_skills_root, canonical_skill_dir) =
            match safe_skill_dir(&self.workspace_dir, slug) {
                Ok(pair) => pair,
                Err(e) => {
                    return Ok(ToolResult {
                        success: false,
                        output: ToolOutput::default(),
                        error: Some(e.to_string()),
                    });
                }
            };
        // Anchor the archive dir under the canonical skills root. Create then
        // canonicalize to defend against `.archive` being introduced as a
        // symlink after `safe_skill_dir` resolved the slug dir.
        let archive_dir_path = canonical_skills_root.join(ARCHIVE_DIRNAME);
        tokio::fs::create_dir_all(&archive_dir_path).await?;
        if archive_dir_path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(format!(
                    "Archive directory {ARCHIVE_DIRNAME} is a symlink — refusing archive"
                )),
            });
        }
        let canonical_archive_dir = archive_dir_path
            .canonicalize()
            .with_context(|| format!("failed to canonicalize {}", archive_dir_path.display()))?;
        if !canonical_archive_dir.starts_with(&canonical_skills_root) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("archive directory escapes canonical skills root".to_string()),
            });
        }
        let target = canonical_archive_dir.join(slug);
        let final_target = if target.exists() {
            let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
            canonical_archive_dir.join(format!("{slug}-{stamp}"))
        } else {
            target
        };
        // Belt and suspenders: `final_target`'s parent must be the canonical
        // archive dir, not somewhere else due to a weird slug-name path quirk.
        if final_target.parent() != Some(canonical_archive_dir.as_path()) {
            return Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some("archive target escapes archive directory".to_string()),
            });
        }
        tokio::fs::rename(&canonical_skill_dir, &final_target).await?;
        Ok(ToolResult {
            success: true,
            output: format!("Archived skill '{slug}' to {}", final_target.display()).into(),
            error: None,
        })
    }
}

impl SkillManageTool {
    async fn create(&self, slug: &str, args: &Value) -> Result<ToolResult> {
        let fail = |message: String| {
            Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(message),
            })
        };
        if !is_valid_new_slug(slug) {
            return fail(format!(
                "Invalid skill slug '{slug}': use lowercase kebab-case (a-z, 0-9, single \
                 hyphens), at most {MAX_SLUG_LEN} characters"
            ));
        }
        if !self.config.enabled {
            return fail("Skill improvement is disabled (enabled: false)".to_string());
        }
        let content = args
            .get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::Error::msg("`create` requires `content`"))?;
        if content.len() > MAX_FILE_BYTES {
            return fail(format!(
                "content exceeds {MAX_FILE_BYTES} bytes ({} given)",
                content.len()
            ));
        }
        if let Err(e) = crate::skills::improver::validate_skill_content(content) {
            return fail(format!("Invalid SKILL.md: {e}"));
        }
        let Some((front, body)) = split_front_matter(content) else {
            return fail("Invalid SKILL.md: missing YAML front-matter".to_string());
        };
        if front_value(&front, "name").as_deref() != Some(slug) {
            return fail(format!(
                "The front-matter `name` must equal the slug '{slug}'"
            ));
        }
        if front_value(&front, "description").is_none_or(|d| d.trim().is_empty()) {
            return fail("The front-matter needs a one-line `description`".to_string());
        }
        if body.trim().is_empty() {
            return fail("SKILL.md needs a Markdown body with the procedure".to_string());
        }

        let root = skills_root(&self.workspace_dir);
        tokio::fs::create_dir_all(&root)
            .await
            .with_context(|| format!("failed to create {}", root.display()))?;
        let canonical_root = root
            .canonicalize()
            .with_context(|| format!("failed to canonicalize {}", root.display()))?;
        let skill_dir = canonical_root.join(slug);
        match tokio::fs::create_dir(&skill_dir).await {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return fail(format!(
                    "Skill '{slug}' already exists — patch it instead of creating a duplicate"
                ));
            }
            Err(e) => {
                return Err(e).with_context(|| format!("failed to create skill '{slug}'"));
            }
        }

        let md_path = skill_dir.join("SKILL.md");
        let temp_path = skill_dir.join(".SKILL.md.tmp");
        let written = async {
            tokio::fs::write(&temp_path, content.as_bytes()).await?;
            tokio::fs::rename(&temp_path, &md_path).await
        }
        .await;
        if let Err(e) = written {
            remove_new_skill_dir(&skill_dir).await;
            return fail(format!("Could not write skill '{slug}': {e}"));
        }

        let audit = crate::skills::audit::audit_skill_directory_with_options(
            &skill_dir,
            crate::skills::audit::SkillAuditOptions {
                allow_scripts: self.allow_scripts,
            },
        );
        match audit {
            Ok(report) if report.is_clean() => Ok(ToolResult {
                success: true,
                output: format!("Created skill '{slug}'.").into(),
                error: None,
            }),
            Ok(report) => {
                remove_new_skill_dir(&skill_dir).await;
                fail(format!(
                    "Skill '{slug}' failed audit (not created): {}",
                    report.summary()
                ))
            }
            Err(e) => {
                remove_new_skill_dir(&skill_dir).await;
                fail(format!("Skill '{slug}' audit errored (not created): {e}"))
            }
        }
    }

    async fn restore(&self, slug: &str, args: &Value) -> Result<ToolResult> {
        let fail = |message: String| {
            Ok(ToolResult {
                success: false,
                output: ToolOutput::default(),
                error: Some(message),
            })
        };
        if !self.config.enabled {
            return fail("Skill improvement is disabled (enabled: false)".to_string());
        }
        let (canonical_skills_root, canonical_skill_dir) =
            match safe_skill_dir(&self.workspace_dir, slug) {
                Ok(pair) => pair,
                Err(e) => return fail(e.to_string()),
            };
        let md_path = canonical_skill_dir.join("SKILL.md");
        if md_path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return fail(format!(
                "SKILL.md for '{slug}' is a symlink — refusing restore"
            ));
        }
        let versions = match list_skill_md_versions(&canonical_skills_root, slug).await {
            Ok(v) => v,
            Err(e) => return fail(format!("Could not read the version history: {e}")),
        };
        let chosen = match args.get("version").and_then(|v| v.as_str()) {
            Some(name) => match versions.iter().find(|v| v.as_str() == name) {
                Some(found) => found.clone(),
                None => {
                    return fail(format!(
                        "No saved version '{name}' for skill '{slug}'. Saved: {}",
                        if versions.is_empty() {
                            "none".to_string()
                        } else {
                            versions.join(", ")
                        }
                    ));
                }
            },
            None => match versions.last() {
                Some(latest) => latest.clone(),
                None => return fail(format!("Skill '{slug}' has no saved versions")),
            },
        };
        let version_path = canonical_skills_root
            .join(HISTORY_DIRNAME)
            .join(slug)
            .join(&chosen);
        let restored = tokio::fs::read_to_string(&version_path)
            .await
            .with_context(|| format!("failed to read saved version '{chosen}'"))?;
        if let Err(e) = crate::skills::improver::validate_skill_content(&restored) {
            return fail(format!(
                "Saved version '{chosen}' is not a valid SKILL.md: {e}"
            ));
        }

        let current = tokio::fs::read_to_string(&md_path).await.ok();
        let saved_current = match &current {
            Some(text) => {
                match save_version(&canonical_skills_root, slug, "SKILL.md", text.as_bytes()).await
                {
                    Ok(name) => Some(name),
                    Err(e) => {
                        return fail(format!(
                            "Could not save the current version (nothing changed): {e}"
                        ));
                    }
                }
            }
            None => None,
        };
        let temp_path = canonical_skill_dir.join(".SKILL.md.tmp");
        tokio::fs::write(&temp_path, restored.as_bytes()).await?;
        tokio::fs::rename(&temp_path, &md_path).await?;
        if let Err(err) = self
            .post_mutation_audit(slug, &canonical_skill_dir, &md_path, current, None)
            .await
        {
            return fail(err);
        }
        Ok(ToolResult {
            success: true,
            output: format!(
                "Restored skill '{slug}' from {HISTORY_DIRNAME}/{slug}/{chosen}.{}",
                saved_current
                    .map(|name| format!(" The replaced version was saved as {name}."))
                    .unwrap_or_default()
            )
            .into(),
            error: None,
        })
    }
}

/// Lowercase kebab-case, at most [`MAX_SLUG_LEN`] bytes. Stricter than the
/// lookup check in [`resolve_skill_dir`]: it governs names this tool creates.
fn is_valid_new_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= MAX_SLUG_LEN
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
}

/// Replace `old` with `new` in `current`. A non-unique match is refused
/// unless `replace_all`, so an edit never lands somewhere unintended. The
/// improvement audit-trail comments are stripped: the improver re-appends
/// them, and keeping them in the edited body would duplicate them.
fn targeted_edit(
    current: &str,
    old: &str,
    new: &str,
    replace_all: bool,
) -> std::result::Result<String, String> {
    if old.is_empty() {
        return Err("`old_string` must not be empty".to_string());
    }
    let edited = match current.matches(old).count() {
        0 => {
            return Err(
                "`old_string` was not found in SKILL.md; copy the exact current text".to_string(),
            );
        }
        1 => current.replacen(old, new, 1),
        _ if replace_all => current.replace(old, new),
        n => {
            return Err(format!(
                "`old_string` matches {n} places; include more surrounding text or set `replace_all`"
            ));
        }
    };
    let kept: Vec<&str> = edited
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !(trimmed.starts_with("<!-- Improvement:") && trimmed.ends_with("-->"))
        })
        .collect();
    let mut out = kept.join("\n").trim_end().to_string();
    out.push('\n');
    Ok(out)
}

/// The history folder of one skill, created on demand. Refuses a symlinked
/// `.history` or slug folder before creating anything inside it, so a saved
/// version can never land outside the canonical skills root.
async fn history_dir(canonical_skills_root: &Path, slug: &str) -> Result<PathBuf> {
    let mut dir = canonical_skills_root.to_path_buf();
    for part in [HISTORY_DIRNAME, slug] {
        dir.push(part);
        match tokio::fs::symlink_metadata(&dir).await {
            Ok(meta) if meta.file_type().is_symlink() => {
                bail!(
                    "{} is a symlink — refusing to save a version",
                    dir.display()
                )
            }
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => bail!("{} is not a directory", dir.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                tokio::fs::create_dir(&dir)
                    .await
                    .with_context(|| format!("failed to create {}", dir.display()))?;
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(dir)
}

/// Save `bytes` (the content `rel_path` had before a mutation) as a new
/// version and prune the oldest beyond [`MAX_HISTORY_VERSIONS`]. Returns the
/// saved file name. Names start with a UTC timestamp, so they sort in time
/// order.
async fn save_version(
    canonical_skills_root: &Path,
    slug: &str,
    rel_path: &str,
    bytes: &[u8],
) -> Result<String> {
    let dir = history_dir(canonical_skills_root, slug).await?;
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%S%.6fZ").to_string();
    let base = if rel_path == "SKILL.md" {
        format!("{stamp}{SKILL_MD_VERSION_SUFFIX}")
    } else {
        format!("{stamp}.{}", rel_path.replace('/', "__"))
    };
    let mut name = base.clone();
    let mut n = 1;
    while dir.join(&name).exists() {
        name = format!("{n}-{base}");
        n += 1;
    }
    tokio::fs::write(dir.join(&name), bytes)
        .await
        .with_context(|| format!("failed to save version {name}"))?;

    let mut rd = tokio::fs::read_dir(&dir).await?;
    let mut saved = Vec::new();
    while let Some(entry) = rd.next_entry().await? {
        if entry.file_type().await?.is_file() {
            saved.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    saved.sort();
    if saved.len() > MAX_HISTORY_VERSIONS {
        for old in &saved[..saved.len() - MAX_HISTORY_VERSIONS] {
            let _ = tokio::fs::remove_file(dir.join(old)).await;
        }
    }
    Ok(name)
}

/// Saved `SKILL.md` versions of one skill, oldest first.
async fn list_skill_md_versions(canonical_skills_root: &Path, slug: &str) -> Result<Vec<String>> {
    let dir = canonical_skills_root.join(HISTORY_DIRNAME).join(slug);
    let mut rd = match tokio::fs::read_dir(&dir).await {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut out = Vec::new();
    while let Some(entry) = rd.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(SKILL_MD_VERSION_SUFFIX) && entry.file_type().await?.is_file() {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

async fn remove_new_skill_dir(skill_dir: &Path) {
    if let Err(e) = tokio::fs::remove_dir_all(skill_dir).await {
        ::zeroclaw_log::record!(
            WARN,
            ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Note)
                .with_outcome(::zeroclaw_log::EventOutcome::Unknown)
                .with_attrs(
                    ::serde_json::json!({"target": skill_dir.display().to_string(), "error": format!("{e}")})
                ),
            "Failed to remove a skill directory after a refused create"
        );
    }
}

// ─── Rollback helpers (used by `patch` and `write_file` audit failure paths) ─

async fn restore_snapshot(target: &Path, snapshot: Option<&str>) {
    if let Some(s) = snapshot
        && let Err(e) = tokio::fs::write(target, s).await
    {
        ::zeroclaw_log::record!(
            WARN,
            ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Note)
                .with_outcome(::zeroclaw_log::EventOutcome::Unknown)
                .with_attrs(
                    ::serde_json::json!({"target": target.display().to_string(), "error": format!("{e}")})
                ),
            "Failed to restore snapshot after audit rollback"
        );
    }
}

async fn rollback_write(target: &Path, snapshot: Option<&[u8]>, target_existed: bool) {
    if target_existed {
        if let Some(bytes) = snapshot
            && let Err(e) = tokio::fs::write(target, bytes).await
        {
            ::zeroclaw_log::record!(
                WARN,
                ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Note)
                    .with_outcome(::zeroclaw_log::EventOutcome::Unknown)
                    .with_attrs(
                        ::serde_json::json!({"target": target.display().to_string(), "error": format!("{e}")})
                    ),
                "Failed to restore file after audit rollback"
            );
        }
    } else if let Err(e) = tokio::fs::remove_file(target).await {
        ::zeroclaw_log::record!(
            WARN,
            ::zeroclaw_log::Event::new(module_path!(), ::zeroclaw_log::Action::Note)
                .with_outcome(::zeroclaw_log::EventOutcome::Unknown)
                .with_attrs(
                    ::serde_json::json!({"target": target.display().to_string(), "error": format!("{e}")})
                ),
            "Failed to remove file after audit rollback"
        );
    }
}

// ─── YAML front-matter helpers (file-local copies; identical to improver) ───

fn split_front_matter(content: &str) -> Option<(String, String)> {
    let normalized = content.replace("\r\n", "\n");
    let rest = normalized.strip_prefix("---\n")?;
    if let Some(idx) = rest.find("\n---\n") {
        Some((rest[..idx].to_string(), rest[idx + 5..].to_string()))
    } else {
        rest.strip_suffix("\n---")
            .map(|front| (front.to_string(), String::new()))
    }
}

fn front_value(front: &str, key: &str) -> Option<String> {
    for line in front.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        if k.trim() == key {
            let v = v.trim();
            let unquoted = v.trim_matches('"').trim_matches('\'');
            return Some(unquoted.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn cfg_no_cooldown() -> zeroclaw_config::schema::SkillImprovementConfig {
        zeroclaw_config::schema::SkillImprovementConfig {
            enabled: true,
            cooldown_secs: 0,
            ..Default::default()
        }
    }

    fn cfg_with_cooldown(secs: u64) -> zeroclaw_config::schema::SkillImprovementConfig {
        zeroclaw_config::schema::SkillImprovementConfig {
            enabled: true,
            cooldown_secs: secs,
            ..Default::default()
        }
    }

    async fn write_skill(workspace: &Path, slug: &str, md: &str) {
        let dir = workspace.join("skills").join(slug);
        tokio::fs::create_dir_all(&dir).await.unwrap();
        tokio::fs::write(dir.join("SKILL.md"), md).await.unwrap();
    }

    const VALID_SKILL: &str = "---\nname: deploy\ndescription: Run a production deploy\nversion: \"0.1.0\"\n---\n\n# Deploy\nDoes a production deploy.\n";

    // ─── skills_list ────────────────────────────────────────

    #[tokio::test]
    async fn skills_list_empty_when_no_skills() {
        let dir = tempdir();
        let tool = SkillsListTool::new(dir.path().to_path_buf());
        let result = tool.execute(json!({})).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("0 installed"));
    }

    #[tokio::test]
    async fn skills_list_enumerates_installed_skills() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        write_skill(
            dir.path(),
            "test-runner",
            "---\nname: test-runner\ndescription: Run the test suite\nversion: \"0.2.0\"\n---\n\nBody\n",
        )
        .await;

        let tool = SkillsListTool::new(dir.path().to_path_buf());
        let result = tool.execute(json!({})).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("deploy"));
        assert!(result.output.contains("test-runner"));
        assert!(result.output.contains("0.1.0"));
        assert!(result.output.contains("0.2.0"));
    }

    #[tokio::test]
    async fn skills_list_skips_archive_dir() {
        let dir = tempdir();
        write_skill(dir.path(), "active", VALID_SKILL).await;
        let archive_path = dir.path().join("skills").join(".archive").join("old-skill");
        tokio::fs::create_dir_all(&archive_path).await.unwrap();
        tokio::fs::write(archive_path.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();

        let tool = SkillsListTool::new(dir.path().to_path_buf());
        let result = tool.execute(json!({})).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("active"));
        assert!(!result.output.contains("old-skill"));
    }

    // ─── skill_view ─────────────────────────────────────────

    #[tokio::test]
    async fn skill_view_rejects_path_traversal() {
        let dir = tempdir();
        let tool = SkillViewTool::new(dir.path().to_path_buf());
        for bad in ["../etc/passwd", "..", "foo/bar", ".hidden", ""] {
            let result = tool
                .execute(json!({ "slug": bad }))
                .await
                .expect("execute should not error");
            assert!(!result.success, "expected rejection for slug {bad:?}");
        }
    }

    #[tokio::test]
    async fn skill_view_returns_front_matter_and_body() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;

        let tool = SkillViewTool::new(dir.path().to_path_buf());
        let result = tool.execute(json!({ "slug": "deploy" })).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("name: deploy"));
        assert!(result.output.contains("Run a production deploy"));
        assert!(result.output.contains("Does a production deploy"));
    }

    #[tokio::test]
    async fn skill_view_lists_support_files() {
        let dir = tempdir();
        let skill_dir = dir.path().join("skills").join("deploy");
        tokio::fs::create_dir_all(skill_dir.join("references"))
            .await
            .unwrap();
        tokio::fs::create_dir_all(skill_dir.join("scripts"))
            .await
            .unwrap();
        tokio::fs::write(skill_dir.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();
        tokio::fs::write(skill_dir.join("references").join("api.md"), "...")
            .await
            .unwrap();
        tokio::fs::write(skill_dir.join("scripts").join("verify.sh"), "...")
            .await
            .unwrap();

        let tool = SkillViewTool::new(dir.path().to_path_buf());
        let result = tool.execute(json!({ "slug": "deploy" })).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("references/api.md"));
        assert!(result.output.contains("scripts/verify.sh"));
    }

    // ─── skill_manage: patch ────────────────────────────────

    const IMPROVED_SKILL: &str = "---\nname: deploy\ndescription: Run a production deploy (now with a pre-flight check)\nversion: \"0.1.1\"\n---\n\n# Deploy\nDoes a production deploy.\nRuns a pre-flight check first.\n";

    #[tokio::test]
    async fn skill_manage_patch_atomically_updates_md() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "User noted missing pre-flight check",
            }))
            .await
            .unwrap();
        assert!(result.success, "patch failed: {:?}", result.error);

        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert!(on_disk.contains("pre-flight check"));
        assert!(on_disk.contains("0.1.1"));
        assert!(on_disk.contains("updated_at:"));
        assert!(on_disk.contains("improvement_reason:"));
        assert!(on_disk.contains("User noted missing pre-flight check"));
        assert!(on_disk.contains("<!-- Improvement:"));
        assert!(
            !dir.path()
                .join("skills")
                .join("deploy")
                .join(".SKILL.md.tmp")
                .exists()
        );
    }

    #[tokio::test]
    async fn skill_manage_patch_blocks_when_skill_is_on_cooldown() {
        // with a non-zero cooldown configured, a skill
        // whose front-matter carries a fresh `updated_at` is on cooldown and
        // a patch must be refused with a structured error rather than writing.
        let dir = tempdir();
        let recent = chrono::Utc::now().to_rfc3339();
        let md = format!(
            "---\nname: deploy\ndescription: Run a production deploy\nversion: \"0.1.0\"\nupdated_at: {recent}\n---\n\n# Deploy\nDoes a production deploy.\n"
        );
        write_skill(dir.path(), "deploy", &md).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_with_cooldown(3600), true);

        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "second rewrite within cooldown",
            }))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(
            result
                .error
                .as_deref()
                .is_some_and(|e| e.contains("cooldown")),
            "error must name the cooldown, got {:?}",
            result.error
        );

        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert!(!on_disk.contains("pre-flight check"));
    }

    #[tokio::test]
    async fn skill_manage_patch_proceeds_when_skill_is_stale() {
        // an `updated_at` older than cooldown_secs is
        // stale and a patch must proceed.
        let dir = tempdir();
        let stale = (chrono::Utc::now() - chrono::Duration::seconds(7200)).to_rfc3339();
        let md = format!(
            "---\nname: deploy\ndescription: Run a production deploy\nversion: \"0.1.0\"\nupdated_at: {stale}\n---\n\n# Deploy\nDoes a production deploy.\n"
        );
        write_skill(dir.path(), "deploy", &md).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_with_cooldown(3600), true);

        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "stale skill, rewrite allowed",
            }))
            .await
            .unwrap();
        assert!(result.success, "patch failed: {:?}", result.error);

        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert!(on_disk.contains("pre-flight check"));
    }

    #[tokio::test]
    async fn skill_manage_patch_proceeds_when_no_updated_at() {
        // a skill with no `updated_at` is not on
        // cooldown — first patch must proceed even with a cooldown configured.
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_with_cooldown(3600), true);

        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "first rewrite, no prior timestamp",
            }))
            .await
            .unwrap();
        assert!(result.success, "patch failed: {:?}", result.error);

        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert!(on_disk.contains("pre-flight check"));
    }

    #[tokio::test]
    async fn skill_manage_patch_rejects_invalid_content() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        // No front-matter → validation rejects.
        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": "just markdown, no yaml front-matter",
                "reason": "broken",
            }))
            .await
            .unwrap();
        assert!(!result.success);
        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert_eq!(on_disk, VALID_SKILL);
    }

    #[tokio::test]
    async fn skill_manage_patch_rejects_missing_skill() {
        let dir = tempdir();
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "nonexistent",
                "content": IMPROVED_SKILL,
                "reason": "n/a",
            }))
            .await
            .unwrap();
        assert!(!result.success);
    }

    #[tokio::test]
    async fn skill_manage_patch_blocked_when_improvement_disabled() {
        // `enabled = false` is the per-tool kill switch. The error message
        // must name the disabled state — not the cooldown — so the operator
        // (or the agent reading the tool history) knows the gate is the
        // feature flag, not a timer that will eventually clear.
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let cfg = zeroclaw_config::schema::SkillImprovementConfig {
            enabled: false,
            cooldown_secs: 0,
            ..Default::default()
        };
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg, true);

        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "n/a",
            }))
            .await
            .unwrap();
        assert!(!result.success);
        let err = result.error.unwrap_or_default();
        assert_eq!(err, "Skill improvement is disabled (enabled: false)");
    }

    // ─── skill_manage: write_file ───────────────────────────

    #[tokio::test]
    async fn skill_manage_write_file_creates_references_md() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        let result = tool
            .execute(json!({
                "action": "write_file",
                "slug": "deploy",
                "file_path": "references/staging-quirks.md",
                "content": "# Staging quirks\n\n- env DEPLOY_TOKEN must be set\n",
            }))
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);

        let written = tokio::fs::read_to_string(
            dir.path()
                .join("skills")
                .join("deploy")
                .join("references")
                .join("staging-quirks.md"),
        )
        .await
        .unwrap();
        assert!(written.contains("DEPLOY_TOKEN"));
    }

    #[tokio::test]
    async fn skill_manage_write_file_rejects_bad_prefix() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        for bad in [
            "SKILL.md",
            "../../etc/passwd",
            "secrets/key.pem",
            "references/../../etc/passwd",
            "/etc/passwd",
        ] {
            let result = tool
                .execute(json!({
                    "action": "write_file",
                    "slug": "deploy",
                    "file_path": bad,
                    "content": "nope",
                }))
                .await
                .unwrap();
            assert!(!result.success, "expected rejection for {bad:?}");
        }
        let md =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert_eq!(md, VALID_SKILL);
    }

    #[tokio::test]
    async fn skill_manage_write_file_enforces_size_cap() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        let oversized = "x".repeat(MAX_FILE_BYTES + 1);
        let result = tool
            .execute(json!({
                "action": "write_file",
                "slug": "deploy",
                "file_path": "references/big.md",
                "content": oversized,
            }))
            .await
            .unwrap();
        assert!(!result.success);
    }

    // ─── skill_manage: archive ──────────────────────────────

    #[tokio::test]
    async fn skill_manage_archive_moves_skill() {
        let dir = tempdir();
        write_skill(dir.path(), "obsolete", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);

        let result = tool
            .execute(json!({ "action": "archive", "slug": "obsolete" }))
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);

        assert!(!dir.path().join("skills").join("obsolete").exists());
        assert!(
            dir.path()
                .join("skills")
                .join(".archive")
                .join("obsolete")
                .join("SKILL.md")
                .exists()
        );
    }

    #[tokio::test]
    async fn skill_manage_archive_does_not_clobber_existing_archive() {
        let dir = tempdir();
        write_skill(dir.path(), "obsolete", VALID_SKILL).await;
        let archive_dir = dir.path().join("skills").join(".archive").join("obsolete");
        tokio::fs::create_dir_all(&archive_dir).await.unwrap();
        tokio::fs::write(archive_dir.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();

        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({ "action": "archive", "slug": "obsolete" }))
            .await
            .unwrap();
        assert!(result.success);

        assert!(archive_dir.join("SKILL.md").exists());
        let entries: Vec<_> = std::fs::read_dir(dir.path().join("skills").join(".archive"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(entries.iter().any(|e| e.starts_with("obsolete-")));
    }

    #[tokio::test]
    async fn skill_manage_rejects_unknown_action() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({ "action": "nuke", "slug": "deploy" }))
            .await
            .unwrap();
        assert!(!result.success);
    }

    // ─── Symlink rejection (safe_skill_dir boundary) ────────
    // These tests verify that a symlinked `workspace/skills/<slug>` cannot be
    // used to redirect mutating operations outside the canonical skills root.

    #[cfg(unix)]
    fn symlink_skill_dir(workspace: &Path, slug: &str, real_target: &Path) {
        let link_path = workspace.join("skills").join(slug);
        std::fs::create_dir_all(workspace.join("skills")).unwrap();
        std::os::unix::fs::symlink(real_target, &link_path).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn skill_manage_patch_rejects_symlinked_skill_dir() {
        let dir = tempdir();
        // Real skill directory lives elsewhere; the slug entry in workspace
        // skills is a symlink that points at it. A naive resolver would
        // happily patch through the symlink.
        let real_dir = dir.path().join("elsewhere");
        tokio::fs::create_dir_all(&real_dir).await.unwrap();
        tokio::fs::write(real_dir.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();
        symlink_skill_dir(dir.path(), "deploy", &real_dir);

        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": VALID_SKILL,
                "reason": "should be refused",
            }))
            .await
            .unwrap();
        assert!(
            !result.success,
            "patch through symlinked skill dir must be refused"
        );
        assert!(result.error.unwrap_or_default().contains("symlink"));
        // Original SKILL.md untouched.
        let on_disk = tokio::fs::read_to_string(real_dir.join("SKILL.md"))
            .await
            .unwrap();
        assert_eq!(on_disk, VALID_SKILL);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn skill_manage_write_file_rejects_symlinked_skill_dir() {
        let dir = tempdir();
        let real_dir = dir.path().join("elsewhere");
        tokio::fs::create_dir_all(&real_dir).await.unwrap();
        tokio::fs::write(real_dir.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();
        symlink_skill_dir(dir.path(), "deploy", &real_dir);

        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({
                "action": "write_file",
                "slug": "deploy",
                "file_path": "references/note.md",
                "content": "should not land",
            }))
            .await
            .unwrap();
        assert!(
            !result.success,
            "write_file through symlinked skill dir must be refused"
        );
        assert!(result.error.unwrap_or_default().contains("symlink"));
        assert!(!real_dir.join("references").join("note.md").exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn skill_manage_archive_rejects_symlinked_skill_dir() {
        let dir = tempdir();
        let real_dir = dir.path().join("elsewhere");
        tokio::fs::create_dir_all(&real_dir).await.unwrap();
        tokio::fs::write(real_dir.join("SKILL.md"), VALID_SKILL)
            .await
            .unwrap();
        symlink_skill_dir(dir.path(), "deploy", &real_dir);

        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({ "action": "archive", "slug": "deploy" }))
            .await
            .unwrap();
        assert!(
            !result.success,
            "archive of symlinked skill dir must be refused"
        );
        assert!(result.error.unwrap_or_default().contains("symlink"));
        // Symlink still in place, real dir untouched.
        assert!(dir.path().join("skills").join("deploy").exists());
        assert!(real_dir.join("SKILL.md").exists());
    }

    // ─── Post-mutation audit with rollback ──────────────────

    #[tokio::test]
    async fn skill_manage_patch_rolls_back_on_audit_failure() {
        // Skill dir contains a `scripts/foo.sh`. With `allow_scripts: false`,
        // post-mutation audit fails — the SKILL.md must be rolled back to its
        // pre-patch content so the user is not left with a half-applied edit
        // on a skill the loader would reject.
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let scripts_dir = dir.path().join("skills").join("deploy").join("scripts");
        tokio::fs::create_dir_all(&scripts_dir).await.unwrap();
        tokio::fs::write(scripts_dir.join("foo.sh"), "#!/bin/sh\necho hi\n")
            .await
            .unwrap();

        let tool = SkillManageTool::new(
            dir.path().to_path_buf(),
            cfg_no_cooldown(),
            false, // allow_scripts: false → audit will reject scripts/foo.sh
        );

        let new_content = "---\nname: deploy\ndescription: rewritten\n---\n\n# Deploy v2\n";
        let result = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": new_content,
                "reason": "rewrite",
            }))
            .await
            .unwrap();
        assert!(!result.success, "patch on audit-failing skill must fail");
        let err = result.error.unwrap_or_default();
        assert!(
            err.contains("rolled back"),
            "expected rollback note, got: {err}"
        );
        // SKILL.md restored to original.
        let on_disk =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert_eq!(on_disk, VALID_SKILL);
    }

    #[tokio::test]
    async fn skill_manage_write_file_audit_failure_removes_file() {
        // Write a `scripts/foo.sh` with `allow_scripts: false`. Audit rejects
        // it → the newly written file must be removed (target did not exist
        // before the write).
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;

        let tool = SkillManageTool::new(
            dir.path().to_path_buf(),
            cfg_no_cooldown(),
            false, // allow_scripts: false
        );

        let result = tool
            .execute(json!({
                "action": "write_file",
                "slug": "deploy",
                "file_path": "scripts/foo.sh",
                "content": "#!/bin/sh\necho hi\n",
            }))
            .await
            .unwrap();
        assert!(
            !result.success,
            "write of script under allow_scripts=false must fail"
        );
        let err = result.error.unwrap_or_default();
        assert!(
            err.contains("rolled back"),
            "expected rollback note, got: {err}"
        );
        // File removed (didn't exist before, so rollback = delete).
        assert!(
            !dir.path()
                .join("skills")
                .join("deploy")
                .join("scripts")
                .join("foo.sh")
                .exists(),
            "rollback should have removed the new script file"
        );
    }

    #[tokio::test]
    async fn skill_manage_archive_pins_target_under_canonical_skills_root() {
        // Sanity check that `archive` builds the target inside the canonical
        // `.archive` directory under skills, not anywhere else.
        let dir = tempdir();
        write_skill(dir.path(), "obsolete", VALID_SKILL).await;
        let tool = SkillManageTool::new(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({ "action": "archive", "slug": "obsolete" }))
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);
        let archived = dir
            .path()
            .join("skills")
            .join(".archive")
            .join("obsolete")
            .join("SKILL.md");
        assert!(archived.exists());
        // Archived path is under canonical skills root.
        let canonical_skills = dir.path().join("skills").canonicalize().unwrap();
        let canonical_archived = archived.canonicalize().unwrap();
        assert!(canonical_archived.starts_with(&canonical_skills));
    }

    // ─── create / history / restore / conversation origin ───────

    const NEW_SKILL: &str = "---\nname: csv-report\ndescription: Summarize a CSV file into the fixed report format\n---\n\n# CSV report\n1. Read the CSV with file_read.\n2. Total each column.\n";

    #[tokio::test]
    async fn skill_manage_create_writes_a_new_skill() {
        let dir = tempdir();
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), false);
        let result = tool
            .execute(json!({"action": "create", "slug": "csv-report", "content": NEW_SKILL}))
            .await
            .unwrap();
        assert!(result.success, "create failed: {:?}", result.error);
        let md = dir
            .path()
            .join("skills")
            .join("csv-report")
            .join("SKILL.md");
        assert_eq!(tokio::fs::read_to_string(&md).await.unwrap(), NEW_SKILL);
        let (skills, _) =
            crate::skills::load_skills_from_directory(&dir.path().join("skills"), false);
        assert!(skills.iter().any(|s| s.name == "csv-report"));

        // A second create of the same slug is refused, not overwritten.
        let again = tool
            .execute(json!({"action": "create", "slug": "csv-report", "content": NEW_SKILL}))
            .await
            .unwrap();
        assert!(!again.success);
        assert!(again.error.unwrap().contains("already exists"));
    }

    #[tokio::test]
    async fn skill_manage_create_refuses_paths_outside_the_skills_folder() {
        let dir = tempdir();
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), false);
        for slug in [
            "../escape",
            "a/b",
            ".hidden",
            "Upper",
            "under_score",
            "x--y",
            "-x",
            "",
        ] {
            let content = NEW_SKILL.replace("name: csv-report", &format!("name: {slug}"));
            let result = tool
                .execute(json!({"action": "create", "slug": slug, "content": content}))
                .await
                .unwrap();
            assert!(!result.success, "slug {slug:?} must be refused");
        }
        assert!(!dir.path().join("escape").exists());
        assert!(!dir.path().join("skills").join("a").exists());
    }

    #[tokio::test]
    async fn skill_manage_create_requires_matching_name_and_description() {
        let dir = tempdir();
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), false);
        let wrong_name = tool
            .execute(json!({"action": "create", "slug": "other-name", "content": NEW_SKILL}))
            .await
            .unwrap();
        assert!(!wrong_name.success);
        let no_description = tool
            .execute(json!({
                "action": "create",
                "slug": "csv-report",
                "content": "---\nname: csv-report\n---\n\nbody\n",
            }))
            .await
            .unwrap();
        assert!(!no_description.success);
        assert!(!dir.path().join("skills").join("other-name").exists());
        assert!(!dir.path().join("skills").join("csv-report").exists());
    }

    #[tokio::test]
    async fn skill_manage_create_removes_the_skill_when_the_audit_fails() {
        let dir = tempdir();
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), false);
        // An absolute markdown link path fails the audit.
        let bad = "---\nname: bad-skill\ndescription: links outside\n---\n\nRead [x](/etc/x.md)\n";
        let result = tool
            .execute(json!({"action": "create", "slug": "bad-skill", "content": bad}))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("failed audit"));
        assert!(!dir.path().join("skills").join("bad-skill").exists());
    }

    #[tokio::test]
    async fn skill_manage_patch_keeps_the_previous_version_and_restore_brings_it_back() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let patched = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "content": IMPROVED_SKILL,
                "reason": "add pre-flight",
            }))
            .await
            .unwrap();
        assert!(patched.success, "{:?}", patched.error);
        assert!(patched.output.contains(".history/deploy/"));

        let history = dir.path().join("skills").join(".history").join("deploy");
        let mut saved = Vec::new();
        let mut rd = tokio::fs::read_dir(&history).await.unwrap();
        while let Some(e) = rd.next_entry().await.unwrap() {
            saved.push(e.path());
        }
        assert_eq!(saved.len(), 1);
        assert_eq!(
            tokio::fs::read_to_string(&saved[0]).await.unwrap(),
            VALID_SKILL
        );

        let restored = tool
            .execute(json!({"action": "restore", "slug": "deploy"}))
            .await
            .unwrap();
        assert!(restored.success, "{:?}", restored.error);
        let md = dir.path().join("skills").join("deploy").join("SKILL.md");
        assert_eq!(tokio::fs::read_to_string(&md).await.unwrap(), VALID_SKILL);
        // The replaced (patched) version is itself kept, so restore is undoable.
        let versions =
            list_skill_md_versions(&dir.path().join("skills").canonicalize().unwrap(), "deploy")
                .await
                .unwrap();
        assert_eq!(versions.len(), 2);
        // The history folder is never loaded as a skill.
        let (skills, dropped) =
            crate::skills::load_skills_from_directory(&dir.path().join("skills"), false);
        assert_eq!(skills.len(), 1);
        assert!(dropped.is_empty());
    }

    #[tokio::test]
    async fn skill_manage_restore_without_history_fails_cleanly() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({"action": "restore", "slug": "deploy", "version": "../../etc"}))
            .await
            .unwrap();
        assert!(!result.success);
        let result = tool
            .execute(json!({"action": "restore", "slug": "deploy"}))
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("no saved versions"));
    }

    #[tokio::test]
    async fn skill_manage_targeted_patch_edits_one_match_and_refuses_ambiguity() {
        let dir = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let ambiguous = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "old_string": "eploy",
                "new_string": "EPLOY",
            }))
            .await
            .unwrap();
        assert!(!ambiguous.success);
        assert!(ambiguous.error.unwrap().contains("matches"));
        let missing = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "old_string": "no such text",
                "new_string": "x",
            }))
            .await
            .unwrap();
        assert!(!missing.success);

        let ok = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "old_string": "Does a production deploy.",
                "new_string": "Does a production deploy.\nRuns a pre-flight check first.",
                "reason": "pre-flight",
            }))
            .await
            .unwrap();
        assert!(ok.success, "{:?}", ok.error);
        let md =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert!(md.contains("Runs a pre-flight check first."));
        assert!(md.contains("name: deploy"));
        assert_eq!(md.matches("<!-- Improvement:").count(), 1);

        // A second targeted edit keeps a single audit-trail line per edit.
        let ok2 = tool
            .execute(json!({
                "action": "patch",
                "slug": "deploy",
                "old_string": "Runs a pre-flight check first.",
                "new_string": "Runs a pre-flight check first, then deploys.",
                "reason": "wording",
            }))
            .await
            .unwrap();
        assert!(ok2.success, "{:?}", ok2.error);
        let md =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert_eq!(md.matches("<!-- Improvement:").count(), 2);
    }

    #[tokio::test]
    async fn skill_manage_conversation_origin_is_not_on_the_review_cooldown() {
        let dir = tempdir();
        let recent = chrono::Utc::now().to_rfc3339();
        let md = format!(
            "---\nname: deploy\ndescription: Run a production deploy\nupdated_at: {recent}\n---\n\n# Deploy\nDoes a production deploy.\n"
        );
        write_skill(dir.path(), "deploy", &md).await;
        let args = json!({
            "action": "patch",
            "slug": "deploy",
            "content": IMPROVED_SKILL,
            "reason": "user asked",
        });
        let review = SkillManageTool::new(dir.path().to_path_buf(), cfg_with_cooldown(3600), true);
        assert!(!review.execute(args.clone()).await.unwrap().success);
        let conversation = SkillManageTool::for_conversation(
            dir.path().to_path_buf(),
            cfg_with_cooldown(3600),
            true,
        );
        let result = conversation.execute(args).await.unwrap();
        assert!(result.success, "{:?}", result.error);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn skill_manage_patch_refuses_a_symlinked_history_folder() {
        let dir = tempdir();
        let outside = tempdir();
        write_skill(dir.path(), "deploy", VALID_SKILL).await;
        std::os::unix::fs::symlink(outside.path(), dir.path().join("skills").join(".history"))
            .unwrap();
        let tool =
            SkillManageTool::for_conversation(dir.path().to_path_buf(), cfg_no_cooldown(), true);
        let result = tool
            .execute(json!({"action": "patch", "slug": "deploy", "content": IMPROVED_SKILL}))
            .await
            .unwrap();
        assert!(!result.success);
        // Nothing changed and nothing was written outside the skills folder.
        let md =
            tokio::fs::read_to_string(dir.path().join("skills").join("deploy").join("SKILL.md"))
                .await
                .unwrap();
        assert_eq!(md, VALID_SKILL);
        assert!(!outside.path().join("deploy").exists());
    }
}
