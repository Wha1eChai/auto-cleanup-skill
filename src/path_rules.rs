use std::env;
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::config::ToolPathConfig;

#[derive(Debug, Clone)]
pub struct ResolvedToolPath {
    pub tool: String,
    pub configured_path: String,
    pub expanded_path: PathBuf,
    pub notes: Option<String>,
    pub kind: String,
    pub scan_git_artifacts: bool,
}

pub fn resolve_tool_paths(tool_paths: &[ToolPathConfig]) -> Vec<ResolvedToolPath> {
    tool_paths
        .iter()
        .map(|tool_path| ResolvedToolPath {
            tool: tool_path.tool.clone(),
            configured_path: tool_path.path.clone(),
            expanded_path: PathBuf::from(expand_env_vars(&tool_path.path)),
            notes: tool_path.notes.clone(),
            kind: tool_path
                .kind
                .clone()
                .unwrap_or_else(|| "directory".to_string()),
            scan_git_artifacts: tool_path.scan_git_artifacts,
        })
        .collect()
}

pub fn expand_env_vars(input: &str) -> String {
    let regex = Regex::new(r"%([^%]+)%").expect("env var regex must compile");
    regex
        .replace_all(input, |captures: &regex::Captures<'_>| {
            env::var(&captures[1]).unwrap_or_else(|_| captures[0].to_string())
        })
        .into_owned()
}

pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{expand_env_vars, normalize_path};
    use std::path::Path;

    #[test]
    fn leaves_missing_env_var_intact() {
        let value = expand_env_vars(r"%DOES_NOT_EXIST%\foo");
        assert!(value.contains("%DOES_NOT_EXIST%"));
    }

    #[test]
    fn normalizes_to_windows_like_string() {
        let normalized = normalize_path(Path::new(r"C:/Users/Test/.claude"));
        assert_eq!(normalized, r"c:\users\test\.claude");
    }
}
