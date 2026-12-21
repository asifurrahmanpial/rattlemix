// Glob matching, as Repomix's ignore patterns use it (picomatch with `dot: true`).
//
// A pattern is a list of segments separated by '/'. A segment that is exactly `**` matches any
// number of path segments, including none. Inside a segment, `*` matches any run of bytes other
// than '/', `?` matches one byte other than '/', `[...]` is a byte class (with `!` or `^` for
// negation and `a-z` ranges), and `\` escapes the next byte. Braces are expanded beforehand.

/// Expands `{a,b}` alternatives into separate patterns. Nested braces are supported.
pub fn expand_braces(pattern: &str) -> Vec<String> {
    let bytes = pattern.as_bytes();
    let mut depth = 0usize;
    let mut open = usize::MAX;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if c == b'{' {
            if depth == 0 {
                open = i;
            }
            depth += 1;
        } else if c == b'}' && depth > 0 {
            depth -= 1;
            if depth == 0 {
                let inner = &pattern[open + 1..i];
                let alternatives = split_top_commas(inner);
                if alternatives.len() < 2 {
                    i += 1;
                    continue;
                }
                let prefix = &pattern[..open];
                let suffix = &pattern[i + 1..];
                let mut out = Vec::new();
                for alt in alternatives {
                    let mut joined = String::new();
                    joined.push_str(prefix);
                    joined.push_str(&alt);
                    joined.push_str(suffix);
                    for e in expand_braces(&joined) {
                        out.push(e);
                    }
                }
                return out;
            }
        }
        i += 1;
    }
    let mut single = Vec::new();
    single.push(pattern.to_string());
    single
}

fn split_top_commas(s: &str) -> Vec<String> {
    let bytes = s.as_bytes();
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if c == b'{' {
            depth += 1;
        } else if c == b'}' && depth > 0 {
            depth -= 1;
        } else if c == b',' && depth == 0 {
            parts.push(s[start..i].to_string());
            start = i + 1;
        }
        i += 1;
    }
    parts.push(s[start..].to_string());
    parts
}

/// Whether one path segment matches one pattern segment (no '/' in either).
pub fn segment_match(pat: &[u8], text: &[u8]) -> bool {
    let mut p = 0usize;
    let mut t = 0usize;
    // Backtracking point for the last `*`.
    let mut star_p = usize::MAX;
    let mut star_t = 0usize;
    while t < text.len() {
        if p < pat.len() {
            let c = pat[p];
            if c == b'*' {
                while p < pat.len() && pat[p] == b'*' {
                    p += 1;
                }
                star_p = p;
                star_t = t;
                continue;
            }
            if c == b'?' {
                p += 1;
                t += 1;
                continue;
            }
            if c == b'[' {
                let (matched, next) = class_match(pat, p, text[t]);
                if next != usize::MAX {
                    if matched {
                        p = next;
                        t += 1;
                        continue;
                    }
                } else if text[t] == b'[' {
                    p += 1;
                    t += 1;
                    continue;
                }
            } else if c == b'\\' && p + 1 < pat.len() {
                if pat[p + 1] == text[t] {
                    p += 2;
                    t += 1;
                    continue;
                }
            } else if c == text[t] {
                p += 1;
                t += 1;
                continue;
            }
        }
        if star_p != usize::MAX {
            star_t += 1;
            t = star_t;
            p = star_p;
            continue;
        }
        return false;
    }
    while p < pat.len() && pat[p] == b'*' {
        p += 1;
    }
    p == pat.len()
}

/// Matches a byte class starting at `pat[start] == '['`. Returns whether `c` is in the class and
/// the index after the closing `]`, or `usize::MAX` if the class is not closed.
fn class_match(pat: &[u8], start: usize, c: u8) -> (bool, usize) {
    let mut i = start + 1;
    let mut negated = false;
    if i < pat.len() && (pat[i] == b'!' || pat[i] == b'^') {
        negated = true;
        i += 1;
    }
    let mut found = false;
    let mut first = true;
    while i < pat.len() {
        let mut lo = pat[i];
        if lo == b']' && !first {
            let result = if negated { !found } else { found };
            return (result, i + 1);
        }
        first = false;
        if lo == b'\\' && i + 1 < pat.len() {
            i += 1;
            lo = pat[i];
        }
        if i + 2 < pat.len() && pat[i + 1] == b'-' && pat[i + 2] != b']' {
            let mut hi = pat[i + 2];
            let mut skip = 3usize;
            if hi == b'\\' && i + 3 < pat.len() {
                hi = pat[i + 3];
                skip = 4;
            }
            if lo <= c && c <= hi {
                found = true;
            }
            i += skip;
        } else {
            if lo == c {
                found = true;
            }
            i += 1;
        }
    }
    (false, usize::MAX)
}

/// A compiled glob: its segments, after brace expansion.
pub struct Glob {
    alternatives: Vec<Vec<Vec<u8>>>,
}

impl Glob {
    pub fn new(pattern: &str) -> Glob {
        let mut alternatives = Vec::new();
        for expanded in expand_braces(pattern) {
            let mut segments = Vec::new();
            for seg in expanded.split('/') {
                segments.push(seg.as_bytes().to_vec());
            }
            alternatives.push(segments);
        }
        Glob { alternatives }
    }

    /// Whether a relative path, split at '/', matches.
    pub fn matches_parts(&self, parts: &[&[u8]]) -> bool {
        for segs in &self.alternatives {
            if segments_match(segs, 0, parts, 0) {
                return true;
            }
        }
        false
    }
}

fn segments_match(pat: &[Vec<u8>], pi: usize, parts: &[&[u8]], ti: usize) -> bool {
    if pi == pat.len() {
        return ti == parts.len();
    }
    let seg = &pat[pi];
    if seg.len() == 2 && seg[0] == b'*' && seg[1] == b'*' {
        // `**` takes zero or more whole segments.
        let mut k = ti;
        loop {
            if segments_match(pat, pi + 1, parts, k) {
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
    segments_match(pat, pi + 1, parts, ti + 1)
}

/// Whether the pattern has a glob character, as Repomix's `/[*?[{]/` test.
pub fn has_magic(s: &str) -> bool {
    for b in s.bytes() {
        if b == b'*' || b == b'?' || b == b'[' || b == b'{' {
            return true;
        }
    }
    false
}
