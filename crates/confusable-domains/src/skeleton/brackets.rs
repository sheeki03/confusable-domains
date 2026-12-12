// SPDX-License-Identifier: AGPL-3.0-only

//! Work around two bracket-resolution defects in unicode-bidi 0.3.18.
//! Remove this adapter when a published version includes servo/unicode-bidi
//! 1743dcf (N0 backwards traversal) and 410b31e (BD16 stack overflow).
//!
//! A matching isolate's contents are invisible to its parent (BD13). Resolve
//! the parent with the initiator and PDI adjacent, so the backwards search
//! stays within a single level run. Each child keeps its own explicit base
//! level. Copy back levels only, before L1: the original text, including
//! all formatting controls, is still used for reordering and mirroring.

use unicode_bidi::{BidiClass::*, BidiDataSource, Level, ParagraphBidiInfo};

pub(super) fn resolve(info: &mut ParagraphBidiInfo<'_>, data: &impl BidiDataSource) {
    let text = info.text;
    // Neither defect is possible without a paired bracket, and BD16 needs
    // at least 64 opening brackets. Avoid scratch storage on ordinary names.
    if (info.paragraph_level.is_ltr() && info.is_pure_ltr)
        || (text.len() < 64 && !text.contains('\u{2069}'))
    {
        return;
    }
    let mut opens = 0;
    let after_isolate = text.find('\u{2069}');
    if !text.char_indices().any(|(i, c)| {
        if data
            .bidi_matched_opening_bracket(c)
            .is_some_and(|b| b.is_open)
        {
            opens += 1;
            opens > 63 || after_isolate.is_some_and(|pdi| i > pdi)
        } else {
            false
        }
    }) {
        return;
    }

    let mut parents = Vec::new();
    let mut scope = Scope::new(info.paragraph_level);
    let mut overflow_isolates = 0_usize;
    for (i, c) in text.char_indices() {
        // The backend has already resolved FSI with a first strong character.
        // An unresolved FSI acts as LRI (X5c). Only valid initiators split
        // scopes; overflowing controls must stay in their enclosing scope.
        let class = info.original_classes[i];
        if class == PDI {
            if overflow_isolates > 0 {
                overflow_isolates -= 1;
            } else if let Some(parent) = parents.pop() {
                scope.finish(data, info);
                scope = parent;
                scope.has_child = true;
            }
        }
        let (level, overridden) = scope.current();
        if !matches!(class, LRE | RLE | LRO | RLO | PDF | BN) {
            scope.start_run(level);
        }
        let ch = if class == ON && !overridden {
            scope.bracket(data, c)
        } else {
            c
        };
        scope.chars.push((i, ch));
        match class {
            RLI | LRI | FSI | RLE | LRE | RLO | LRO => {
                let isolate = matches!(class, RLI | LRI | FSI);
                let next = if matches!(class, RLI | RLE | RLO) {
                    level.new_explicit_next_rtl()
                } else {
                    level.new_explicit_next_ltr()
                };
                match next {
                    Ok(next) if overflow_isolates == 0 && scope.overflow_embeddings == 0 => {
                        if isolate {
                            parents.push(scope);
                            scope = Scope::new(next);
                        } else {
                            scope.embeddings.push((next, matches!(class, RLO | LRO)));
                        }
                    }
                    _ if isolate => overflow_isolates += 1,
                    _ if overflow_isolates == 0 => scope.overflow_embeddings += 1,
                    _ => {}
                }
            }
            PDF if overflow_isolates == 0 => {
                if scope.overflow_embeddings > 0 {
                    scope.overflow_embeddings -= 1;
                } else {
                    scope.embeddings.pop();
                }
            }
            _ => {}
        }
    }
    scope.finish(data, info);
    for parent in parents {
        parent.finish(data, info);
    }
}

struct Scope {
    base: Level,
    embeddings: Vec<(Level, bool)>,
    overflow_embeddings: usize,
    chars: Vec<(usize, char)>,
    has_child: bool,
    run_level: Level,
    run_start: usize,
    openings: Vec<char>,
    overflow: bool,
    changed: bool,
}

impl Scope {
    fn new(base: Level) -> Self {
        Self {
            base,
            embeddings: Vec::new(),
            overflow_embeddings: 0,
            chars: Vec::new(),
            has_child: false,
            run_level: base,
            run_start: 0,
            openings: Vec::new(),
            overflow: false,
            changed: false,
        }
    }

    fn current(&self) -> (Level, bool) {
        self.embeddings
            .last()
            .copied()
            .unwrap_or((self.base, false))
    }

    fn start_run(&mut self, level: Level) {
        if self.run_level != level {
            self.run_level = level;
            self.run_start = self.chars.len();
            self.openings.clear();
            self.overflow = false;
        }
    }

    fn bracket(&mut self, data: &impl BidiDataSource, c: char) -> char {
        let Some(pair) = data.bidi_matched_opening_bracket(c) else {
            return c;
        };
        self.changed |= self.has_child;
        if self.overflow {
            return '!';
        }
        if pair.is_open {
            if self.openings.len() == 63 {
                // BD16 discards *all* pairs in this isolating run sequence.
                // '!' has the same ON class but no paired-bracket property.
                for (_, ch) in &mut self.chars[self.run_start..] {
                    if data.bidi_matched_opening_bracket(*ch).is_some() {
                        *ch = '!';
                    }
                }
                self.changed = true;
                self.overflow = true;
                return '!';
            }
            self.openings.push(pair.opening);
        } else if let Some(index) = self.openings.iter().rposition(|&open| open == pair.opening) {
            self.openings.truncate(index);
        }
        c
    }

    fn finish(self, data: &impl BidiDataSource, info: &mut ParagraphBidiInfo<'_>) {
        if !self.changed {
            return;
        }
        let flat: String = self.chars.iter().map(|&(_, c)| c).collect();
        let resolved = ParagraphBidiInfo::new_with_data_source(data, &flat, Some(self.base));
        for ((i, _), (j, _)) in self.chars.into_iter().zip(flat.char_indices()) {
            // A neutral substitute can be shorter than the original bracket.
            let width = info.text[i..].chars().next().unwrap().len_utf8();
            info.levels[i..i + width].fill(resolved.levels[j]);
        }
    }
}
