pub mod mcp;
pub mod nb;
pub mod paths;

/// Command-line configuration for the MCP server.
#[derive(Clone)]
pub struct Config {
    /// Default notebook (CLI --notebook overrides NB_MCP_NOTEBOOK env var).
    pub notebook: Option<String>,
    /// Defer commit signing to the untouched user git configuration
    /// (`--allow-commit-signing` / `NB_MCP_ALLOW_COMMIT_SIGNING`).
    /// Default `false` preserves library checkpoint suppression
    /// (`disable_commit_signatures=true`).
    pub allow_commit_signing: bool,
    /// Allow URL import fetches (`--allow-network` /
    /// `NB_MCP_ALLOW_NETWORK`). Default `false`: zero network activity.
    pub allow_network: bool,
    /// Initialize newly created notebooks for Git LFS
    /// (`--initialize-lfs` / `NB_MCP_INITIALIZE_LFS`). Default `false`.
    pub initialize_lfs: bool,
    /// Admit non-textual imports without LFS backing
    /// (`--allow-nontextual-without-lfs` /
    /// `NB_MCP_ALLOW_NONTEXTUAL_WITHOUT_LFS`). Default `false`.
    pub allow_nontextual_without_lfs: bool,
    /// Store selection policy (`--nbrc-mode` / `NB_MCP_NBRC_MODE`).
    /// Default `parse` (the upstream library default).
    pub nbrc_mode: nb::ResolutionMode,
    /// Automatically create missing notebooks.
    pub create_notebook: bool,
    /// Allow new notes to be created at notebook root.
    pub allow_top_level_notes: bool,
    /// Show notebook and state paths, then exit.
    pub show_paths: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            notebook: None,
            allow_commit_signing: false,
            allow_network: false,
            initialize_lfs: false,
            allow_nontextual_without_lfs: false,
            nbrc_mode: nb::ResolutionMode::default(),
            create_notebook: true,
            allow_top_level_notes: false,
            show_paths: false,
        }
    }
}

/// Parse a `--nbrc-mode` / `NB_MCP_NBRC_MODE` value. Missing or
/// unrecognized values are startup errors, never a silent default.
pub fn parse_nbrc_mode(value: &str) -> Result<nb::ResolutionMode, String> {
    match value.trim() {
        "ignore" => Ok(nb::ResolutionMode::IgnoreNbrc),
        "parse" => Ok(nb::ResolutionMode::ParseNbrc),
        "evaluate" => Ok(nb::ResolutionMode::EvaluateNbrc),
        other => Err(format!(
            "invalid nbrc mode `{other}`: expected one of \
             ignore, parse, evaluate"
        )),
    }
}

impl Config {
    /// Convert to an `nb_api::Config`, resolving `NB_MCP_NOTEBOOK` as fallback.
    ///
    /// Resolution order for notebook name:
    /// 1. `self.notebook` (CLI --notebook)
    /// 2. `NB_MCP_NOTEBOOK` env var
    /// 3. Git-derived fallback (handled by `nb_api::NbClient::new`)
    pub fn to_nb_api_config(&self) -> nb_api::Config {
        let notebook = self
            .notebook
            .clone()
            .or_else(|| std::env::var("NB_MCP_NOTEBOOK").ok());
        nb_api::Config {
            notebook,
            create_notebook: self.create_notebook,
            allow_top_level_notes: self.allow_top_level_notes,
            nbrc_mode: self.nbrc_mode,
            disable_commit_signatures: !self.allow_commit_signing,
            access_network: self.allow_network,
            initialize_lfs: self.initialize_lfs,
            allow_nontextual_without_lfs: self.allow_nontextual_without_lfs,
            ..Default::default()
        }
    }
}
