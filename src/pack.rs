// Searching, reading and rendering, as Repomix's packager does with its default options.

use std::cmp::Ordering;
use std::io::Write;

use crate::collate::{compare_paths, locale_compare};
use crate::ignore::{git_exclude_to_glob, GitRules, GlobRules, DEFAULT_IGNORE};

pub struct Packed {
    pub bytes: usize,
    pub files: usize,
    pub tree_entries: usize,
}

/// Counts what it writes.
struct Counted<W: Write> {
    inner: W,
    bytes: usize,
}

impl<W: Write> Counted<W> {
    fn put(&mut self, s: &str) -> Result<(), String> {
        self.bytes += s.len();
        match self.inner.write_all(s.as_bytes()) {
            Ok(()) => Ok(()),
            Err(_) => Err(String::from("cannot write the output")),
        }
    }
}

const MAX_FILE_SIZE: u64 = 50 * 1024 * 1024;

const IGNORE_FILES: [&str; 3] = [".gitignore", ".ignore", ".repomixignore"];

/// The extensions of binary-extensions@3, which Repomix's is-binary-path uses.
const BINARY_EXTENSIONS: [&str; 271] = [
    "3dm", "3ds", "3g2", "3gp", "7z", "a", "aac", "adp", "afdesign", "afphoto", "afpub", "ai",
    "aif", "aiff", "alz", "ape", "apk", "appimage", "ar", "arj", "asf", "au", "avi", "bak", "baml",
    "bh", "bin", "bk", "bmp", "btif", "bz2", "bzip2", "cab", "caf", "cgm", "class", "cmx", "cpio",
    "cr2", "cr3", "cur", "dat", "dcm", "dds", "deb", "dex", "djvu", "dll", "dmg", "dng", "doc",
    "docm", "docx", "dot", "dotm", "dra", "DS_Store", "dsk", "dts", "dtshd", "dvb", "dwg", "dxf",
    "dylib", "ecelp4800", "ecelp7470", "ecelp9600", "egg", "eol", "eot", "epub", "exe", "f4v",
    "fbs", "fh", "fla", "flac", "flatpak", "fli", "flv", "fpx", "fst", "fvt", "g3", "gh", "gif",
    "graffle", "gz", "gzip", "h261", "h263", "h264", "icns", "ico", "ief", "img", "ipa", "iso",
    "jar", "jpeg", "jpg", "jpgv", "jpm", "jxr", "key", "ktx", "lha", "lib", "lvp", "lz", "lzh",
    "lzma", "lzo", "m3u", "m4a", "m4v", "mar", "mdi", "mht", "mid", "midi", "mj2", "mka", "mkv",
    "mmr", "mng", "mobi", "mov", "movie", "mp3", "mp4", "mp4a", "mpeg", "mpg", "mpga", "msi", "msp",
    "mxu", "nef", "npx", "numbers", "nupkg", "o", "odp", "ods", "odt", "oga", "ogg", "ogv", "otf",
    "ott", "p12", "pages", "pbm", "pcx", "pdb", "pdf", "pea", "pfx", "pgm", "pic", "png", "pnm",
    "pot", "potm", "potx", "ppa", "ppam", "ppm", "pps", "ppsm", "ppsx", "ppt", "pptm", "pptx",
    "psd", "pya", "pyc", "pyo", "pyv", "qt", "rar", "ras", "raw", "resources", "rgb", "rip", "rlc",
    "rmf", "rmvb", "rpm", "rtf", "rz", "s3m", "s7z", "scpt", "sgi", "shar", "snap", "sil",
    "sketch", "slk", "smv", "snk", "so", "sqlite", "sqlite3", "stl", "suo", "sub", "swf", "tar",
    "tbz", "tbz2", "tga", "tgz", "thmx", "tif", "tiff", "tlz", "ttc", "ttf", "txz", "udf", "uvh",
    "uvi", "uvm", "uvp", "uvs", "uvu", "viv", "vob", "war", "wasm", "wav", "wax", "wbmp", "wdp",
    "weba", "webm", "webp", "whl", "wim", "wm", "wma", "wmv", "wmx", "woff", "woff2", "wrm", "wvx",
    "xbm", "xif", "xla", "xlam", "xls", "xlsb", "xlsm", "xlsx", "xlt", "xltm", "xltx", "xm",
    "xmind", "xpi", "xpm", "xwd", "xz", "z", "zip", "zipx",
];

/// Node's `path.extname(p).slice(1).toLowerCase()`.
fn extension(path: &str) -> String {
    let base = match path.rfind('/') {
        Some(i) => &path[i + 1..],
        None => path,
    };
    // A leading dot does not start an extension.
    let bytes = base.as_bytes();
    let mut start = 0usize;
    while start < bytes.len() && bytes[start] == b'.' {
        start += 1;
    }
    match base[start..].rfind('.') {
        Some(i) => base[start + i + 1..].to_ascii_lowercase(),
        None => String::new(),
    }
}

fn is_binary_path(path: &str) -> bool {
    let ext = extension(path);
    if ext.is_empty() {
        return false;
    }
    for e in BINARY_EXTENSIONS.iter() {
        if *e == ext.as_str() {
            return true;
        }
    }
    false
}

fn has_text_bom(b: &[u8]) -> bool {
    (b.len() >= 3 && b[0] == 0xef && b[1] == 0xbb && b[2] == 0xbf)
        || (b.len() >= 4 && b[0] == 0x00 && b[1] == 0x00 && b[2] == 0xfe && b[3] == 0xff)
        || (b.len() >= 4 && b[0] == 0xff && b[1] == 0xfe && b[2] == 0x00 && b[3] == 0x00)
        || (b.len() >= 4 && b[0] == 0x84 && b[1] == 0x31 && b[2] == 0x95 && b[3] == 0x33)
        || (b.len() >= 2 && b[0] == 0xfe && b[1] == 0xff)
        || (b.len() >= 2 && b[0] == 0xff && b[1] == 0xfe)
}

/// The whitespace that JavaScript's `String.prototype.trim` removes.
fn is_js_space(c: char) -> bool {
    match c {
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2028}'
        | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}' => true,
        _ => ('\u{2000}'..='\u{200a}').contains(&c),
    }
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Reads one file as Repomix's readRawFile does, or None if it is skipped.
fn read_text(full: &str, rel: &str) -> Option<String> {
    if is_binary_path(rel) {
        return None;
    }
    let bytes = match std::fs::read(full) {
        Ok(b) => b,
        Err(_) => return None,
    };
    if bytes.len() as u64 > MAX_FILE_SIZE {
        return None;
    }
    if !has_text_bom(&bytes) && bytes.contains(&0u8) {
        return None;
    }
    // Repomix falls back to guessing a legacy encoding here; this port skips such files.
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(_) => return None,
    };
    Some(text)
}

struct Walker {
    root: String,
    globs: GlobRules,
    git: GitRules,
    files: Vec<String>,
}

fn join(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_string()
    } else {
        format!("{}/{}", base, name)
    }
}

impl Walker {
    fn full(&self, rel: &str) -> String {
        if rel.is_empty() {
            self.root.clone()
        } else {
            format!("{}/{}", self.root, rel)
        }
    }

    fn load_ignore_files(&mut self, rel_dir: &str) {
        for name in IGNORE_FILES.iter() {
            let path = self.full(&join(rel_dir, name));
            if let Ok(content) = std::fs::read_to_string(&path) {
                self.git.add_file(rel_dir, &content);
            }
        }
    }

    fn walk(&mut self, rel_dir: &str) {
        self.load_ignore_files(rel_dir);
        let entries = match std::fs::read_dir(self.full(rel_dir)) {
            Ok(e) => e,
            Err(_) => return,
        };
        let mut dirs: Vec<String> = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };
            let name = match entry.file_name().into_string() {
                Ok(n) => n,
                Err(_) => continue,
            };
            let kind = match entry.file_type() {
                Ok(k) => k,
                Err(_) => continue,
            };
            let rel = join(rel_dir, &name);
            if kind.is_dir() {
                if !self.globs.dir_pruned(&rel) && !self.git.ignored(&rel, true) {
                    dirs.push(rel);
                }
            } else if kind.is_file() {
                if !self.globs.file_ignored(&rel) && !self.git.ignored(&rel, false) {
                    self.files.push(rel);
                }
            }
            // Symbolic links are not followed, and fast-glob does not list them as files.
        }
        for d in dirs {
            self.walk(&d);
        }
    }
}

/// Lexically resolves `p` against the current folder, as Node's `path.resolve`.
fn absolute(p: &str) -> String {
    let joined = if p.starts_with('/') {
        p.to_string()
    } else {
        let cwd = match std::env::current_dir() {
            Ok(c) => c.to_string_lossy().into_owned(),
            Err(_) => String::from("/"),
        };
        format!("{}/{}", cwd, p)
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    let mut out = String::new();
    for part in parts {
        out.push('/');
        out.push_str(part);
    }
    if out.is_empty() {
        out.push('/');
    }
    out
}

/// Node's `path.relative` for two absolute, normalized paths.
fn relative(from: &str, to: &str) -> String {
    let f: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let t: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0usize;
    while common < f.len() && common < t.len() && f[common] == t[common] {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    let mut i = common;
    while i < f.len() {
        parts.push(String::from(".."));
        i += 1;
    }
    let mut j = common;
    while j < t.len() {
        parts.push(t[j].to_string());
        j += 1;
    }
    parts.join("/")
}

struct Node {
    name: String,
    is_dir: bool,
    children: Vec<Node>,
}

fn add_path(root: &mut Node, path: &str) {
    let parts: Vec<&str> = path.split('/').collect();
    let mut node = root;
    let mut i = 0usize;
    while i < parts.len() {
        let last = i + 1 == parts.len();
        let mut found = usize::MAX;
        let mut k = 0usize;
        while k < node.children.len() {
            if node.children[k].name == parts[i] {
                found = k;
                break;
            }
            k += 1;
        }
        if found == usize::MAX {
            node.children.push(Node { name: parts[i].to_string(), is_dir: !last, children: Vec::new() });
            found = node.children.len() - 1;
        }
        node = &mut node.children[found];
        i += 1;
    }
}

fn sort_tree(node: &mut Node) {
    node.children.sort_by(|a, b| {
        if a.is_dir == b.is_dir {
            locale_compare(&a.name, &b.name)
        } else if a.is_dir {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    });
    for child in node.children.iter_mut() {
        sort_tree(child);
    }
}

fn render_tree(node: &Node, prefix: &str, out: &mut String) {
    for child in node.children.iter() {
        out.push_str(prefix);
        out.push_str(&child.name);
        if child.is_dir {
            out.push('/');
        }
        out.push('\n');
        if child.is_dir {
            let deeper = format!("{}  ", prefix);
            render_tree(child, &deeper, out);
        }
    }
}

const SUMMARY: &str = "This file is a merged representation of the entire codebase, combined into a single document by Repomix.
The content has been processed where security check has been disabled.

<file_summary>
This section contains a summary of this file.

<purpose>
This file contains a packed representation of the entire repository's contents.
It is designed to be easily consumable by AI systems for analysis, code review,
or other automated processes.
</purpose>

<file_format>
The content is organized as follows:
1. This summary section
2. Repository information
3. Directory structure
4. Repository files (if enabled)
5. Multiple file entries, each consisting of:
  - File path as an attribute
  - Full contents of the file
</file_format>

<usage_guidelines>
- This file should be treated as read-only. Any changes should be made to the
  original repository files, not this packed version.
- When processing this file, use the file path to distinguish
  between different files in the repository.
- Be aware that this file may contain sensitive information. Handle it with
  the same level of security as you would the original repository.
</usage_guidelines>

<notes>
- Some files may have been excluded based on .gitignore rules and Repomix's configuration
- Binary files are not included in this packed representation. Please refer to the Repository Structure section for a complete list of file paths, including binary files
- Files matching patterns in .gitignore are excluded
- Files matching default ignore patterns are excluded
- Security check has been disabled - content may contain sensitive information
</notes>

</file_summary>

";

pub fn pack<W: Write>(dir: &str, output: Option<&str>, sink: W) -> Result<Packed, String> {
    let root = dir.trim_end_matches('/').to_string();
    let root = if root.is_empty() { String::from("/") } else { root };
    match std::fs::metadata(&root) {
        Ok(m) => {
            if !m.is_dir() {
                return Err(format!("Target path is not a directory: {}", dir));
            }
        }
        Err(_) => return Err(format!("Target path does not exist: {}", dir)),
    }

    let mut patterns: Vec<String> = Vec::new();
    for p in DEFAULT_IGNORE.iter() {
        patterns.push(p.to_string());
    }
    // The output file, relative to the target folder. Repomix adds it even with --stdout.
    let out_name = match output {
        Some(o) => o,
        None => "repomix-output.xml",
    };
    let out_rel = relative(&absolute(&root), &absolute(out_name));
    if !patterns.contains(&out_rel) {
        patterns.push(out_rel);
    }
    if let Ok(exclude) = std::fs::read_to_string(format!("{}/.git/info/exclude", root)) {
        for line in exclude.split('\n') {
            let t = js_trim(line);
            if t.is_empty() || t.starts_with('#') || t.starts_with('!') {
                continue;
            }
            let g = git_exclude_to_glob(t);
            if !patterns.contains(&g) {
                patterns.push(g);
            }
        }
    }
    // In a worktree, `.git` is a file, and Repomix ignores it by name.
    if let Ok(git) = std::fs::read_to_string(format!("{}/.git", root)) {
        if git.starts_with("gitdir:") {
            let mut k = 0usize;
            while k < patterns.len() {
                if patterns[k] == ".git/**" {
                    patterns.remove(k);
                    patterns.push(String::from(".git"));
                    break;
                }
                k += 1;
            }
        }
    }

    let mut walker = Walker { root: root.clone(), globs: GlobRules::new(&patterns), git: GitRules::new(), files: Vec::new() };
    walker.walk("");
    let mut paths = walker.files;
    paths.sort_by(|a, b| compare_paths(a, b));

    let mut tree = Node { name: String::from("root"), is_dir: true, children: Vec::new() };
    for p in paths.iter() {
        add_path(&mut tree, p);
    }
    sort_tree(&mut tree);
    let mut tree_text = String::new();
    render_tree(&tree, "", &mut tree_text);

    // The files are streamed one at a time, so memory holds the tree and one file.
    let mut out = Counted { inner: sink, bytes: 0 };
    out.put(SUMMARY)?;
    out.put("<directory_structure>\n")?;
    out.put(js_trim(&tree_text))?;
    out.put("\n</directory_structure>\n\n<files>\nThis section contains the contents of the repository's files.\n\n")?;
    let mut count = 0usize;
    for p in paths.iter() {
        let full = format!("{}/{}", root, p);
        let text = match read_text(&full, p) {
            Some(t) => t,
            None => continue,
        };
        out.put("<file path=\"")?;
        out.put(p)?;
        out.put("\">\n")?;
        out.put(js_trim(&text))?;
        out.put("\n</file>\n\n")?;
        count += 1;
    }
    out.put("</files>\n")?;
    if out.inner.flush().is_err() {
        return Err(String::from("cannot write the output"));
    }
    Ok(Packed { bytes: out.bytes, files: count, tree_entries: paths.len() })
}
