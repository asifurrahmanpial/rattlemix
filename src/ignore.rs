// Ignore rules: `.gitignore`, `.ignore` and `.repomixignore` files (gitignore semantics, as
// globby feeds them to the `ignore` package), plus Repomix's default glob patterns.

use crate::glob::{has_magic, segment_match, Glob};

/// One line of an ignore file, relative to the folder that holds the file.
struct Rule {
    base: String,
    /// The number of segments in `base`.
    base_depth: usize,
    segments: Vec<Vec<u8>>,
    negate: bool,
    dir_only: bool,
}

pub struct GitRules {
    rules: Vec<Rule>,
}

/// Strips a byte order mark and the trailing whitespace that git ignores (an escaped space stays).
fn clean_line(line: &str) -> String {
    let mut s = line.trim_start_matches('\u{feff}').to_string();
    if s.ends_with('\r') {
        s.pop();
    }
    loop {
        let len = s.len();
        if len == 0 {
            break;
        }
        let last = s.as_bytes()[len - 1];
        if last == b' ' || last == b'\t' {
            if len >= 2 && s.as_bytes()[len - 2] == b'\\' {
                break;
            }
            s.pop();
        } else {
            break;
        }
    }
    s
}

impl GitRules {
    pub fn new() -> GitRules {
        GitRules { rules: Vec::new() }
    }

    /// Adds the lines of an ignore file found in folder `base` ("" for the root).
    pub fn add_file(&mut self, base: &str, content: &str) {
        for raw in content.split('\n') {
            let line = clean_line(raw);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut pat: &str = &line;
            let mut negate = false;
            if pat.starts_with('!') {
                negate = true;
                pat = &pat[1..];
            } else if pat.starts_with("\\!") || pat.starts_with("\\#") {
                pat = &pat[1..];
            }
            let mut dir_only = false;
            let mut body = pat.to_string();
            while body.ends_with('/') {
                body.pop();
                dir_only = true;
            }
            if body.is_empty() {
                continue;
            }
            // A pattern starting with "./" matches nothing in git.
            if body.starts_with("./") {
                continue;
            }
            let anchored = body.contains('/');
            let mut text = body.trim_start_matches('/').to_string();
            if !anchored {
                text = format!("**/{}", text);
            }
            let mut segments = Vec::new();
            for seg in text.split('/') {
                segments.push(seg.as_bytes().to_vec());
            }
            let base_depth = if base.is_empty() { 0 } else { base.split('/').count() };
            self.rules.push(Rule { base: base.to_string(), base_depth, segments, negate, dir_only });
        }
    }

    /// Whether `path` (relative to the root, '/'-separated) is ignored, given that none of its
    /// parent folders is. The last rule that matches decides.
    pub fn ignored(&self, path: &str, is_dir: bool) -> bool {
        let mut verdict = false;
        let parts = split_parts(path);
        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }
            if verdict != rule.negate {
                // This rule could not change the verdict.
                continue;
            }
            let skip: usize = if rule.base.is_empty() {
                0
            } else if path.len() > rule.base.len()
                && path.starts_with(rule.base.as_str())
                && path.as_bytes()[rule.base.len()] == b'/'
            {
                rule.base_depth
            } else {
                continue;
            };
            if seg_list_match(&rule.segments, 0, &parts[skip..], 0) {
                verdict = !rule.negate;
            }
        }
        verdict
    }
}

fn split_parts(path: &str) -> Vec<&[u8]> {
    let mut parts: Vec<&[u8]> = Vec::new();
    for p in path.split('/') {
        parts.push(p.as_bytes());
    }
    parts
}

fn seg_list_match(pat: &[Vec<u8>], pi: usize, parts: &[&[u8]], ti: usize) -> bool {
    if pi == pat.len() {
        return ti == parts.len();
    }
    let seg = &pat[pi];
    if seg.len() == 2 && seg[0] == b'*' && seg[1] == b'*' {
        if pi + 1 == pat.len() {
            // A trailing `/**` matches everything inside, but not the folder itself.
            return ti < parts.len();
        }
        let mut k = ti;
        loop {
            if seg_list_match(pat, pi + 1, parts, k) {
                return true;
            }
            if k == parts.len() {
                return false;
            }
            k += 1;
        }
    }
    if ti == parts.len() {
        return false;
    }
    if !segment_match(seg, parts[ti]) {
        return false;
    }
    seg_list_match(pat, pi + 1, parts, ti + 1)
}

/// Repomix's built-in ignore list (src/config/defaultIgnore.ts).
pub const DEFAULT_IGNORE: [&str; 86] = [
    ".git/**", ".hg/**", ".hgignore", ".svn/**", "**/node_modules/**", "**/bower_components/**",
    "**/jspm_packages/**", "vendor/**", "**/.bundle/**", "**/.gradle/**", "target/**", "logs/**",
    "**/*.log", "**/npm-debug.log*", "**/yarn-debug.log*", "**/yarn-error.log*", "pids/**",
    "*.pid", "*.seed", "*.pid.lock", "lib-cov/**", "coverage/**", ".nyc_output/**", ".grunt/**",
    ".lock-wscript", "build/Release/**", "typings/**", "**/.npm/**", ".eslintcache",
    ".rollup.cache/**", ".webpack.cache/**", ".parcel-cache/**", ".sass-cache/**", "*.cache",
    ".node_repl_history", "*.tgz", "**/.yarn/**", "**/.yarn-integrity", ".env", ".next/**",
    ".nuxt/**", ".vuepress/dist/**", ".serverless/**", ".fusebox/**", ".dynamodb/**", "dist/**",
    "**/.DS_Store", "**/Thumbs.db", ".idea/**", ".vscode/**", "**/*.swp", "**/*.swo", "**/*.swn",
    "**/*.bak", "build/**", "out/**", "tmp/**", "temp/**", "**/repomix-output.*",
    "**/repopack-output.*", "**/package-lock.json", "**/yarn-error.log", "**/yarn.lock",
    "**/pnpm-lock.yaml", "**/bun.lockb", "**/bun.lock", "**/__pycache__/**", "**/*.py[cod]",
    "**/venv/**", "**/.venv/**", "**/.pytest_cache/**", "**/.mypy_cache/**",
    "**/.ipynb_checkpoints/**", "**/Pipfile.lock", "**/poetry.lock", "**/uv.lock",
    "**/Cargo.lock", "**/Cargo.toml.orig", "**/target/**", "**/*.rs.bk", "**/composer.lock",
    "**/Gemfile.lock", "**/go.sum", "**/mix.lock", "**/stack.yaml.lock",
    "**/cabal.project.freeze",
];

/// Repomix's normalizeGlobPattern and expandIgnorePattern.
pub fn expand_ignore_pattern(pattern: &str) -> Vec<String> {
    let normalized: String = if pattern.ends_with('/') && !pattern.ends_with("**/") {
        pattern[..pattern.len() - 1].to_string()
    } else if pattern.starts_with("**/") && !pattern.contains("/**") {
        format!("{}/**", pattern)
    } else {
        pattern.to_string()
    };
    let last = match pattern.rfind('/') {
        Some(i) => &pattern[i + 1..],
        None => pattern,
    };
    let mut out = Vec::new();
    if normalized == format!("{}/**", pattern) && has_magic(last) {
        out.push(pattern.to_string());
    }
    out.push(normalized);
    out
}

/// Glob patterns that exclude a path (fast-glob's `ignore` option).
pub struct GlobRules {
    globs: Vec<Glob>,
    /// The `P` of every pattern `P/**`, to skip whole folders while walking.
    prunes: Vec<Glob>,
}

impl GlobRules {
    pub fn new(patterns: &[String]) -> GlobRules {
        let mut globs = Vec::new();
        let mut prunes = Vec::new();
        for p in patterns {
            for e in expand_ignore_pattern(p) {
                if e.ends_with("/**") {
                    prunes.push(Glob::new(&e[..e.len() - 3]));
                }
                globs.push(Glob::new(&e));
            }
        }
        GlobRules { globs, prunes }
    }

    pub fn file_ignored(&self, path: &str) -> bool {
        let parts = split_parts(path);
        for g in &self.globs {
            if g.matches_parts(&parts) {
                return true;
            }
        }
        false
    }

    pub fn dir_pruned(&self, path: &str) -> bool {
        let parts = split_parts(path);
        for g in &self.prunes {
            if g.matches_parts(&parts) {
                return true;
            }
        }
        false
    }
}

/// Repomix's gitExcludePatternToGlob, for `.git/info/exclude`.
pub fn git_exclude_to_glob(pattern: &str) -> String {
    if pattern.starts_with('/') {
        return pattern[1..].to_string();
    }
    let name = if pattern.ends_with('/') { &pattern[..pattern.len() - 1] } else { pattern };
    if name.contains('/') {
        pattern.to_string()
    } else {
        format!("**/{}", pattern)
    }
}
