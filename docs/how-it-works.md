# How rattlemix works

rattlemix reproduces what `repomix --no-security-check --no-git-sort-by-changes` writes, byte for
byte. Each source file maps to one part of Repomix's pipeline (paths are in
[yamadashy/repomix](https://github.com/yamadashy/repomix)).

| File | What it does | Repomix code it follows |
|---|---|---|
| `src/main.rs` | Reads the arguments and picks the output: a file (default `repomix-output.xml`) or stdout. | `src/cli/` |
| `src/pack.rs` | Walks the folder, reads each file, builds the file tree and streams the XML. | `src/core/packager.ts`, `src/core/file/` |
| `src/ignore.rs` | Applies `.gitignore`, `.ignore` and `.repomixignore` with gitignore rules, Repomix's default ignore list and `.git/info/exclude`. | `src/config/defaultIgnore.ts`, `src/core/file/fileSearch.ts` (globby and `ignore`) |
| `src/glob.rs` | Matches glob patterns, with `**`, `*`, `?`, `[...]` classes and `{a,b}` braces. | picomatch with `dot: true` |
| `src/collate.rs` | Sorts paths the way Node's `localeCompare` does, so the file order matches. | `src/core/file/filePathSort.ts` |

## The steps

1. **Build the ignore list.** Repomix's default patterns, plus the output file's own path (Repomix
   adds it even with `--stdout`), plus the lines of `.git/info/exclude`. In a git worktree, where
   `.git` is a file, `.git` is ignored by name.
2. **Walk the folder.** At each folder rattlemix loads that folder's ignore files, then lists its
   entries. A folder that a rule excludes is skipped whole, so ignored trees such as `node_modules`
   are never read. Symbolic links are skipped, because Repomix's file search (fast-glob) doesn't list them as files.
3. **Sort the paths.** At the first segment where two paths differ, folders come before files, and
   names compare as Node's en-US collation does: punctuation, then digits, then letters with case
   ignored first and lowercase before uppercase on ties.
4. **Render the tree** of every listed path into the `<directory_structure>` section.
5. **Stream the files.** Each file is read, checked and written one at a time, so memory holds the
   tree and one file. A file is skipped when its extension is on Repomix's binary list, it is over
   50 MB, it holds a zero byte without a text byte order mark, or it isn't valid UTF-8. The
   contents are trimmed as JavaScript's `trim()` does.

Streaming is why rattlemix can pack folders that Repomix can't. On the whole anthropics/rattle repo
(689 MB of output) Repomix stops with "Output size exceeds JavaScript string limit", and
rattlemix finishes in about 2 seconds.

## Where the output can differ from Repomix

These are the known gaps, also listed in the README:

- Files that aren't valid UTF-8 are skipped. Repomix tries to guess a legacy encoding first.
- `.gitignore` files in folders above the target aren't read.
- Names outside Latin scripts sort by code point, where Node uses full Unicode collation.
- `repomix.config.json` is ignored, so a folder that has one packs with defaults.

To check a folder, run `bench/compare.sh DIR path/to/rattlemix`. It exits 0 when the two outputs
are identical.
