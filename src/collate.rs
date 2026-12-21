// String order of `String.prototype.localeCompare` in Node's default (en-US, ICU root) collation,
// for the characters that file names use. Punctuation and symbols sort before digits, digits
// before letters, letters compare without case first, and then lowercase sorts before uppercase.

use std::cmp::Ordering;

/// ICU root order of printable ASCII, as Node sorts it.
const ASCII_ORDER: &[u8] =
    b" _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ";

/// The base letter of each character from U+00C0 to U+017F, or '.' if it has none.
const LATIN_BASES: &[u8] = b"AAAAAA.CEEEEIIII.NOOOOO.OUUUUY..aaaaaa.ceeeeiiii.nooooo.ouuuuy.yAaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIi..JjKk.LlLlLl..LlNnNnNn...OoOoOo..RrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZz.";

/// The ASCII letter that an accented Latin letter sorts with, if any.
fn latin_base(c: char) -> Option<u8> {
    let code = c as u32;
    if code >= 0xC0 && code < 0x180 {
        let b = LATIN_BASES[(code - 0xC0) as usize];
        if b != b'.' {
            return Some(b);
        }
    }
    None
}

/// The primary weight of a character: letters share one weight for both cases and accents.
fn primary(c: char) -> u32 {
    let c = match latin_base(c) {
        Some(b) => b as char,
        None => c,
    };
    let code = c as u32;
    if code < 0x80 {
        let b = code as u8;
        let lower = b.to_ascii_lowercase();
        let mut i = 0usize;
        while i < ASCII_ORDER.len() {
            if ASCII_ORDER[i] == lower {
                return i as u32 + 1;
            }
            i += 1;
        }
        // Control characters are ignorable in ICU; give them the lowest weight.
        return 0;
    }
    // Outside ASCII, sort after the ASCII letters by code point.
    0x200 + code
}

fn is_upper(c: char) -> bool {
    match latin_base(c) {
        Some(b) => b.is_ascii_uppercase(),
        None => c.is_ascii_uppercase(),
    }
}

/// The secondary weight: an accented letter sorts after the plain one.
fn secondary(c: char) -> u32 {
    if latin_base(c).is_some() { c as u32 } else { 0 }
}

pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars();
    let mut bi = b.chars();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => break,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let px = primary(x);
                let py = primary(y);
                if px != py {
                    return px.cmp(&py);
                }
            }
        }
    }
    // Equal at the primary level: plain letters before accented ones.
    let mut ai = a.chars();
    let mut bi = b.chars();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                let sx = secondary(x);
                let sy = secondary(y);
                if sx != sy {
                    return sx.cmp(&sy);
                }
            }
            _ => break,
        }
    }
    // Then lowercase first, at the first position where case differs.
    let mut ai = a.chars();
    let mut bi = b.chars();
    loop {
        match (ai.next(), bi.next()) {
            (Some(x), Some(y)) => {
                let ux = is_upper(x);
                let uy = is_upper(y);
                if ux != uy {
                    return if ux { Ordering::Greater } else { Ordering::Less };
                }
            }
            _ => break,
        }
    }
    a.cmp(b)
}

/// Repomix's sortPaths: at the first differing segment, folders come before files, and otherwise
/// the segments compare with localeCompare.
pub fn compare_paths(a: &str, b: &str) -> Ordering {
    let pa: Vec<&str> = a.split('/').collect();
    let pb: Vec<&str> = b.split('/').collect();
    let n = if pa.len() < pb.len() { pa.len() } else { pb.len() };
    let mut i = 0usize;
    while i < n {
        if pa[i] != pb[i] {
            let last_a = i == pa.len() - 1;
            let last_b = i == pb.len() - 1;
            if !last_a && last_b {
                return Ordering::Less;
            }
            if last_a && !last_b {
                return Ordering::Greater;
            }
            return locale_compare(pa[i], pb[i]);
        }
        i += 1;
    }
    pa.len().cmp(&pb.len())
}
