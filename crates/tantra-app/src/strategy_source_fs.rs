//! Filesystem [`StrategySource`]: builtin strategies plus TOML manifests found
//! in manifest directories (native hosts only; `tantra-ui-core` stays I/O-free).

use std::path::PathBuf;

use tantra_ui_core::strategy::{
    StrategyBridge, StrategyDescriptor, StrategySource, StrategySourceError,
};

/// Manifest directories probed by default, relative to the working directory.
pub fn default_manifest_dirs() -> Vec<PathBuf> {
    [
        "manifests/strategies",
        "tantra-strategies/manifests/strategies",
        "../tantra-strategies/manifests/strategies",
        "../../tantra-strategies/manifests/strategies",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect()
}

/// Lists strategy manifests (`*.toml`) from a set of directories.
///
/// Missing directories are skipped (they are optional search locations); an
/// unreadable existing directory or manifest is a typed error.
#[derive(Debug, Clone)]
pub struct FsStrategySource {
    dirs: Vec<PathBuf>,
}

impl FsStrategySource {
    /// Source over explicit directories.
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self { dirs }
    }
}

impl Default for FsStrategySource {
    fn default() -> Self {
        Self::new(default_manifest_dirs())
    }
}

impl StrategySource for FsStrategySource {
    fn list(&self) -> Result<Vec<StrategyDescriptor>, StrategySourceError> {
        let mut out = Vec::new();
        for dir in self.dirs.iter().filter(|d| d.is_dir()) {
            let entries = std::fs::read_dir(dir)
                .map_err(|e| StrategySourceError::Unavailable(format!("{}: {e}", dir.display())))?;
            let mut paths: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("toml"))
                .collect();
            paths.sort();
            for path in paths {
                let content = std::fs::read_to_string(&path).map_err(|e| {
                    StrategySourceError::Unavailable(format!("{}: {e}", path.display()))
                })?;
                let desc = StrategyBridge::parse_manifest(&content).map_err(|e| {
                    StrategySourceError::Malformed(format!("{}: {e}", path.display()))
                })?;
                out.push(desc);
            }
        }
        Ok(out)
    }
}

/// Builtin strategies overlaid with filesystem manifests (manifest wins on id).
pub fn discover_with_fs(
    source: &FsStrategySource,
) -> Result<Vec<StrategyDescriptor>, StrategySourceError> {
    use tantra_ui_core::strategy::BuiltinStrategySource;
    StrategyBridge::discover_from(&[&BuiltinStrategySource, source])
}
