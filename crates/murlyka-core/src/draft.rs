//! Live dictation draft: user deletions and typed text over the raw partial.
//!
//! Deleted spans and insertions use character (Unicode scalar value) indices
//! into the raw model text, so multi-byte Cyrillic text is never sliced by bytes.

/// Kind of a user insertion: punctuation sign or typed text character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InsertKind {
    /// Punctuation sign from `.,!?;:`: attached and deduplicated against model signs.
    Sign,
    /// Any other typed printable character, including space.
    Text,
}

/// One user insertion anchored at a character offset in the raw model text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Insertion {
    /// Character offset in [`DraftEditor::raw`] where the character attaches.
    offset: usize,
    /// Inserted character.
    ch: char,
    /// Whether the character is a punctuation sign or typed text.
    kind: InsertKind,
}

/// Source of one visible draft character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Character at this character index in the raw model text.
    Raw(usize),
    /// Character at this index in [`DraftEditor::inserted`].
    Ins(usize),
    /// Synthetic separator space between recognized and typed text.
    Sep,
}

/// Pure live-draft editor over the recognizer's cumulative partial text.
#[derive(Debug, Clone, Default)]
pub struct DraftEditor {
    raw: String,
    deleted: Vec<(usize, usize)>,
    inserted: Vec<Insertion>,
}

impl DraftEditor {
    /// Creates an empty editor with no raw text and no edits.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the raw text and all user edits.
    pub fn reset(&mut self) {
        self.raw.clear();
        self.deleted.clear();
        self.inserted.clear();
    }

    /// Last accepted raw partial from the recognizer.
    #[must_use]
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// Visible draft: raw text minus deletions plus insertions, normalized.
    #[must_use]
    pub fn draft(&self) -> String {
        self.render().0
    }

    /// Whether the visible draft has no non-whitespace characters.
    ///
    /// Equivalent to `draft().is_empty()` without rendering the draft text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        let raw_empty = self.raw.chars().enumerate().all(|(index, ch)| {
            ch.is_whitespace()
                || self
                    .deleted
                    .iter()
                    .any(|&(start, end)| index >= start && index < end)
        });
        let raw_len = self.raw.chars().count();
        raw_empty
            && self
                .inserted
                .iter()
                .all(|insertion| insertion.offset > raw_len || insertion.ch.is_whitespace())
    }

    /// Appends a typed character to the end of the visible draft.
    ///
    /// Control characters are ignored. Punctuation signs (`.`, `,`, `!`, `?`,
    /// `;`, `:`) are ignored on an empty draft or when repeated at the end; a
    /// space is ignored on an empty draft. Returns whether the character was
    /// added.
    pub fn type_char(&mut self, ch: char) -> bool {
        if ch.is_control() {
            return false;
        }
        let kind = if is_sign(ch) {
            InsertKind::Sign
        } else {
            InsertKind::Text
        };
        let (draft, mapping) = self.render();
        if kind == InsertKind::Sign {
            if draft.is_empty() || draft.ends_with(ch) {
                return false;
            }
        } else if ch.is_whitespace() && draft.is_empty() {
            return false;
        }
        let offset = match mapping.last() {
            Some(&Source::Ins(index)) => self
                .inserted
                .get(index)
                .map_or_else(|| self.raw.chars().count(), |insertion| insertion.offset),
            Some(&Source::Raw(index)) => index + 1,
            Some(Source::Sep) | None => self.raw.chars().count(),
        };
        self.inserted.push(Insertion { offset, ch, kind });
        true
    }

    /// Erases the last typed character or recognized word at the draft end.
    ///
    /// Trailing typed whitespace is dropped first. When the last visible
    /// character is typed, it is removed together with its hidden trailing
    /// whitespace; when it is recognized text, the last word is deleted with
    /// its punctuation as before. Returns `false` when nothing changed.
    pub fn backspace(&mut self) -> bool {
        let mut changed = self.drop_trailing_typed_whitespace();
        let (draft, mapping) = self.render();
        match mapping.last().copied() {
            Some(Source::Ins(index)) => {
                if index < self.inserted.len() {
                    self.inserted.remove(index);
                    changed = true;
                }
            }
            Some(Source::Raw(_)) => {
                if self.delete_last_word(&draft, &mapping) {
                    changed = true;
                }
            }
            Some(Source::Sep) | None => {}
        }
        changed
    }

    /// Reconciles a new cumulative partial with the user edits.
    ///
    /// Returns `false` for an empty partial or one identical to the current raw text.
    pub fn apply_partial(&mut self, text: &str) -> bool {
        if text.is_empty() || text == self.raw {
            return false;
        }
        let old: Vec<char> = self.raw.chars().collect();
        let new: Vec<char> = text.chars().collect();
        let old_len = old.len();
        let new_len = new.len();

        if new.starts_with(&old) {
            let tail = &new[old_len..];
            if let Some(&first) = tail.first()
                && !first.is_whitespace()
            {
                // Punctuation or letters glued to the deleted tail belong to
                // the deleted word, so grow its span to keep them hidden.
                let extra = tail.iter().take_while(|ch| !ch.is_whitespace()).count();
                for span in &mut self.deleted {
                    if span.1 == old_len {
                        span.1 = (span.1 + extra).min(new_len);
                    }
                }
            }
            text.clone_into(&mut self.raw);
            self.shift_end_insertions(&old, &new);
            return true;
        }

        text.clone_into(&mut self.raw);
        self.rebase_edits(&old, &new);
        true
    }

    /// Applies the final text through the same reconciliation and returns the draft.
    ///
    /// An empty final text keeps the current state and returns the current draft.
    pub fn apply_final(&mut self, text: &str) -> String {
        self.apply_partial(text);
        self.draft()
    }

    /// Moves insertions anchored at the end of an unfinished word past the
    /// completed word.
    fn shift_end_insertions(&mut self, old: &[char], new: &[char]) {
        if self.inserted.is_empty() {
            return;
        }
        let Some(&last_old) = old.last() else {
            return;
        };
        let Some(tail) = new.get(old.len()..) else {
            return;
        };
        let Some(&first_tail) = tail.first() else {
            return;
        };
        if !last_old.is_alphanumeric() || !first_tail.is_alphanumeric() {
            return;
        }
        let mut word_end = old.len();
        while new.get(word_end).is_some_and(|ch| ch.is_alphanumeric()) {
            word_end += 1;
        }
        for insertion in &mut self.inserted {
            if insertion.offset == old.len() {
                insertion.offset = word_end;
            }
        }
    }

    /// Re-anchors deleted spans and insertions after a tail revision.
    fn rebase_edits(&mut self, old: &[char], new: &[char]) {
        let prefix = common_prefix_len(old, new);
        let suffix = common_suffix_len(old, new, prefix);
        let old_len = old.len();
        let new_len = new.len();
        let old_mid_end = old_len - suffix;
        let new_mid_end = new_len - suffix;
        let grow = new_len - old_len.min(new_len);
        let shrink = old_len - new_len.min(old_len);
        let shift = |index: usize| (index + grow).saturating_sub(shrink);

        let mut spans = Vec::with_capacity(self.deleted.len());
        for &(start, end) in &self.deleted {
            if end <= prefix {
                spans.push((start, end));
            } else if start >= old_mid_end {
                spans.push((shift(start), shift(end)));
            } else if let Some(mapped) =
                relocate_span(old, new, start, end, prefix, old_mid_end, new_mid_end)
                && mapped.1 > mapped.0
            {
                spans.push(mapped);
            }
        }
        self.deleted.clear();
        for (start, end) in spans {
            self.add_deleted(start, end);
        }

        for insertion in &mut self.inserted {
            if insertion.offset <= prefix {
                insertion.offset = snap_to_word_end(new, insertion.offset);
                continue;
            }
            let offset = if insertion.offset == old_len {
                // Text anchored at the end of the old raw stays at the end of
                // the revised raw instead of landing inside a rewritten word.
                new_len
            } else if insertion.offset >= old_mid_end && suffix > 0 {
                shift(insertion.offset)
            } else {
                insertion.offset.min(new_len)
            };
            insertion.offset = snap_to_word_end(new, offset);
        }
    }

    /// Adds a character span to the deleted set, clamping and merging it.
    ///
    /// Zero-length spans are kept: a relocated deletion clamped to the end of
    /// a shorter partial still marks where glued punctuation must stay hidden.
    fn add_deleted(&mut self, start: usize, end: usize) {
        let len = self.raw.chars().count();
        let start = start.min(len);
        let end = end.min(len);
        if start > end {
            return;
        }
        self.deleted.push((start, end));
        self.deleted.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::with_capacity(self.deleted.len());
        for (span_start, span_end) in self.deleted.drain(..) {
            if let Some(last) = merged.last_mut()
                && span_start <= last.1
            {
                last.1 = last.1.max(span_end);
                continue;
            }
            merged.push((span_start, span_end));
        }
        self.deleted = merged;
    }

    /// Removes trailing typed whitespace hidden by the end trim.
    ///
    /// Whitespace insertions that come after the last visible non-whitespace
    /// item are trailing, even when whitespace collapsing hid them.
    fn drop_trailing_typed_whitespace(&mut self) -> bool {
        let raw: Vec<char> = self.raw.chars().collect();
        let mut deleted = vec![false; raw.len()];
        for &(start, end) in &self.deleted {
            let from = start.min(raw.len());
            let to = end.min(raw.len());
            if from < to
                && let Some(flags) = deleted.get_mut(from..to)
            {
                flags.fill(true);
            }
        }
        let mut insertions_at: Vec<Vec<usize>> = vec![Vec::new(); raw.len() + 1];
        for (index, insertion) in self.inserted.iter().enumerate() {
            if let Some(bucket) = insertions_at.get_mut(insertion.offset) {
                bucket.push(index);
            }
        }

        let mut position = 0usize;
        let mut last_non_whitespace = None;
        let mut whitespace_insertions = Vec::new();
        for index in 0..=raw.len() {
            for &ins_index in &insertions_at[index] {
                let Some(insertion) = self.inserted.get(ins_index) else {
                    continue;
                };
                position += 1;
                if insertion.ch.is_whitespace() {
                    whitespace_insertions.push((position, ins_index, insertion.kind));
                } else {
                    last_non_whitespace = Some(position);
                }
            }
            if index == raw.len() {
                break;
            }
            if deleted[index] {
                continue;
            }
            position += 1;
            if !raw[index].is_whitespace() {
                last_non_whitespace = Some(position);
            }
        }

        let cutoff = last_non_whitespace.unwrap_or(0);
        let mut drop: Vec<usize> = whitespace_insertions
            .into_iter()
            .filter(|&(at, _, kind)| at > cutoff && kind == InsertKind::Text)
            .map(|(_, index, _)| index)
            .collect();
        if drop.is_empty() {
            return false;
        }
        drop.sort_unstable();
        let mut index = 0usize;
        self.inserted.retain(|_| {
            let keep = drop.binary_search(&index).is_err();
            index += 1;
            keep
        });
        true
    }

    /// Deletes the last visible word of the draft including attached signs.
    fn delete_last_word(&mut self, draft: &str, mapping: &[Source]) -> bool {
        let chars: Vec<char> = draft.chars().collect();
        let end = chars.len();
        let mut start = end;
        while start > 0 && !chars[start - 1].is_whitespace() {
            start -= 1;
        }
        if start == end {
            return false;
        }
        let Some(word) = mapping.get(start..end) else {
            return false;
        };

        let mut raw_min = usize::MAX;
        let mut raw_max = 0;
        let mut has_raw = false;
        let mut ins_indices = Vec::new();
        for &source in word {
            match source {
                Source::Raw(index) => {
                    raw_min = raw_min.min(index);
                    raw_max = raw_max.max(index);
                    has_raw = true;
                }
                Source::Ins(index) => ins_indices.push(index),
                Source::Sep => {}
            }
        }
        if has_raw {
            // Drop hidden insertions, such as a model-deduplicated sign,
            // anchored inside the deleted raw span so they cannot reappear;
            // visible insertions at the same offset belong to other words.
            let mut visible = vec![false; self.inserted.len()];
            for &source in mapping {
                if let Source::Ins(index) = source
                    && let Some(flag) = visible.get_mut(index)
                {
                    *flag = true;
                }
            }
            for (index, insertion) in self.inserted.iter().enumerate() {
                if !visible[index] && insertion.offset >= raw_min && insertion.offset <= raw_max {
                    ins_indices.push(index);
                }
            }
        }
        Self::remove_insertions(&mut self.inserted, &mut ins_indices);
        if has_raw {
            self.add_deleted(raw_min, raw_max.saturating_add(1));
        }
        true
    }

    /// Removes insertion entries by index; remaining entries shift in place.
    fn remove_insertions(inserted: &mut Vec<Insertion>, indices: &mut Vec<usize>) {
        if indices.is_empty() {
            return;
        }
        indices.sort_unstable();
        indices.dedup();
        let mut index = 0usize;
        inserted.retain(|_| {
            let keep = indices.binary_search(&index).is_err();
            index += 1;
            keep
        });
    }

    /// Renders the draft text and the source of each visible character.
    fn render(&self) -> (String, Vec<Source>) {
        let mut items = self.normalized_items();
        while items.last().is_some_and(|&(_, ch)| ch.is_whitespace()) {
            items.pop();
        }
        let text: String = items.iter().map(|&(_, ch)| ch).collect();
        let mapping = items.into_iter().map(|(source, _)| source).collect();
        (text, mapping)
    }

    /// Walks the raw text once, applying deletions, insertions and join rules.
    fn normalized_items(&self) -> Vec<(Source, char)> {
        let raw: Vec<char> = self.raw.chars().collect();
        let mut deleted = vec![false; raw.len()];
        for &(start, end) in &self.deleted {
            let from = start.min(raw.len());
            let to = end.min(raw.len());
            if from < to
                && let Some(flags) = deleted.get_mut(from..to)
            {
                flags.fill(true);
            }
        }

        let mut insertions_at: Vec<Vec<usize>> = vec![Vec::new(); raw.len() + 1];
        for (index, insertion) in self.inserted.iter().enumerate() {
            if let Some(bucket) = insertions_at.get_mut(insertion.offset) {
                bucket.push(index);
            }
        }

        let mut items = Vec::new();
        for index in 0..=raw.len() {
            for &ins_index in &insertions_at[index] {
                let Some(insertion) = self.inserted.get(ins_index) else {
                    continue;
                };
                if insertion.kind == InsertKind::Sign
                    && raw_has_sign_at(&raw, &deleted, index, insertion.ch)
                {
                    continue;
                }
                self.push_item(&mut items, Source::Ins(ins_index), insertion.ch);
            }
            if index == raw.len() {
                break;
            }
            if deleted[index] {
                continue;
            }
            self.push_item(&mut items, Source::Raw(index), raw[index]);
        }
        items
    }

    /// Pushes one item with whitespace collapsing and synthetic join spaces.
    fn push_item(&self, items: &mut Vec<(Source, char)>, source: Source, ch: char) {
        if ch.is_whitespace() {
            if items.is_empty() || items.last().is_some_and(|&(_, last)| last.is_whitespace()) {
                return;
            }
            items.push((source, ' '));
            return;
        }
        let typed_sign = match source {
            Source::Ins(index) => self
                .inserted
                .get(index)
                .is_some_and(|insertion| insertion.kind == InsertKind::Sign),
            _ => false,
        };
        // A typed sign attaches to the preceding text even after a typed space.
        if typed_sign && items.last().is_some_and(|&(_, last)| last.is_whitespace()) {
            items.pop();
        }
        if let Some(&(prev_source, prev_ch)) = items.last()
            && !prev_ch.is_whitespace()
            && self.needs_separator(items, prev_source, source, ch)
        {
            items.push((Source::Sep, ' '));
        }
        items.push((source, ch));
    }

    /// Whether a word across a raw/text boundary needs a separator space.
    fn needs_separator(
        &self,
        items: &[(Source, char)],
        prev_source: Source,
        source: Source,
        ch: char,
    ) -> bool {
        if !ch.is_alphanumeric() {
            return false;
        }
        let is_kind = |index: usize, kind: InsertKind| {
            self.inserted
                .get(index)
                .is_some_and(|insertion| insertion.kind == kind)
        };
        match (prev_source, source) {
            (Source::Raw(_), Source::Ins(index)) => is_kind(index, InsertKind::Text),
            (Source::Ins(index), Source::Raw(_)) => {
                if is_kind(index, InsertKind::Text) {
                    return true;
                }
                // Typed text ending in signs still meets recognized text as typed.
                let mut before_signs = items.len();
                while before_signs > 0 {
                    match items[before_signs - 1].0 {
                        Source::Ins(sign) if is_kind(sign, InsertKind::Sign) => before_signs -= 1,
                        _ => break,
                    }
                }
                before_signs > 0
                    && matches!(
                        items[before_signs - 1].0,
                        Source::Ins(text) if is_kind(text, InsertKind::Text)
                    )
            }
            _ => false,
        }
    }
}

fn is_sign(ch: char) -> bool {
    matches!(ch, '.' | ',' | '!' | '?' | ';' | ':')
}

/// Model already has the same sign at the same position, so skip the insertion.
fn raw_has_sign_at(raw: &[char], deleted: &[bool], offset: usize, sign: char) -> bool {
    raw.get(offset) == Some(&sign) && deleted.get(offset) == Some(&false)
}

fn common_prefix_len(a: &[char], b: &[char]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

fn common_suffix_len(a: &[char], b: &[char], prefix_len: usize) -> usize {
    let limit = a.len().min(b.len()).saturating_sub(prefix_len);
    a.iter()
        .rev()
        .zip(b.iter().rev())
        .take(limit)
        .take_while(|(x, y)| x == y)
        .count()
}

/// Moves an offset inside an alphanumeric word to the end of that word so a
/// revised partial cannot split the word around a user insertion.
fn snap_to_word_end(text: &[char], offset: usize) -> usize {
    if offset == 0 || offset >= text.len() {
        return offset;
    }
    if !text[offset - 1].is_alphanumeric() || !text[offset].is_alphanumeric() {
        return offset;
    }
    let mut end = offset;
    while text.get(end).is_some_and(|ch| ch.is_alphanumeric()) {
        end += 1;
    }
    end
}

/// Widens `[start, end)` to word boundaries within `text`.
fn word_bounds(text: &[char], start: usize, end: usize) -> (usize, usize) {
    let mut start = start.min(text.len());
    let mut end = end;
    while start > 0 && !text[start - 1].is_whitespace() {
        start -= 1;
    }
    while end < text.len() && !text[end].is_whitespace() {
        end += 1;
    }
    (start, end)
}

/// Finds `needle` in `haystack` at the position closest to `target`.
fn nearest_occurrence(haystack: &[char], needle: &[char], target: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let last_start = haystack.len() - needle.len();
    (0..=last_start)
        .filter(|&pos| haystack[pos..pos + needle.len()] == *needle)
        .min_by_key(|&pos| pos.abs_diff(target))
}

/// Relocates a deleted span intersecting the changed middle of a revised partial.
fn relocate_span(
    old: &[char],
    new: &[char],
    start: usize,
    end: usize,
    prefix: usize,
    old_mid_end: usize,
    new_mid_end: usize,
) -> Option<(usize, usize)> {
    let deleted = old.get(start..end).filter(|text| !text.is_empty())?;
    let mid_new = new.get(prefix..new_mid_end)?;
    let rel_start = start.max(prefix) - prefix;
    if let Some(pos) = nearest_occurrence(mid_new, deleted, rel_start) {
        let mapped_start = prefix + pos;
        return Some((mapped_start, mapped_start + deleted.len()));
    }

    let rel_end = end.min(old_mid_end).saturating_sub(prefix);
    if rel_end <= rel_start {
        return None;
    }
    let (token_start, token_end) = word_bounds(mid_new, rel_start, rel_end);
    let keep_from = if start < prefix {
        start
    } else {
        prefix + token_start
    };
    Some((keep_from, prefix + token_end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor_with(raw: &str) -> DraftEditor {
        let mut editor = DraftEditor::new();
        assert!(editor.apply_partial(raw));
        editor
    }

    fn type_str(editor: &mut DraftEditor, text: &str) {
        for ch in text.chars() {
            assert!(editor.type_char(ch), "type {ch:?}");
        }
    }

    #[test]
    fn is_empty_matches_draft_and_tracks_edits() {
        let blank = editor_with("   ");
        assert_eq!(blank.is_empty(), blank.draft().is_empty());
        assert!(blank.is_empty());

        let mut editor = editor_with("утро");
        assert!(!editor.is_empty());
        assert!(editor.type_char('.'));
        assert_eq!(editor.draft(), "утро.");
        assert!(!editor.is_empty());
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "утро");
        assert_eq!(editor.is_empty(), editor.draft().is_empty());
        assert!(!editor.is_empty());
        assert!(editor.backspace());
        assert_eq!(editor.is_empty(), editor.draft().is_empty());
        assert!(editor.is_empty());
    }

    #[test]
    fn type_letter_into_empty_draft() {
        let mut editor = DraftEditor::new();
        assert!(editor.type_char('п'));
        assert_eq!(editor.draft(), "п");
        assert_eq!(editor.raw(), "");
    }

    #[test]
    fn type_words_with_spaces() {
        let mut editor = DraftEditor::new();
        type_str(&mut editor, "hello world");
        assert_eq!(editor.draft(), "hello world");
    }

    #[test]
    fn type_digits_and_non_sign_symbols() {
        let mut editor = editor_with("цена");
        type_str(&mut editor, " 100%");
        assert_eq!(editor.draft(), "цена 100%");

        let mut cyrillic = DraftEditor::new();
        type_str(&mut cyrillic, "привет, мир");
        assert_eq!(cyrillic.draft(), "привет, мир");
    }

    #[test]
    fn space_and_control_on_empty_are_ignored() {
        let mut editor = DraftEditor::new();
        assert!(!editor.type_char(' '));
        assert!(!editor.type_char('\t'));
        assert!(!editor.type_char('\n'));
        assert!(!editor.type_char('\u{7f}'));
        assert_eq!(editor.draft(), "");

        let mut blank = editor_with("   ");
        assert!(!blank.type_char(' '));
        assert_eq!(blank.draft(), "");
        assert!(blank.type_char('k'));
        assert_eq!(blank.draft(), "k");
    }

    #[test]
    fn signs_append_and_repeat_is_ignored() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(!editor.type_char('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(editor.type_char('!'));
        assert_eq!(editor.draft(), "который час?!");
        assert!(editor.type_char('x'));
        assert_eq!(editor.draft(), "который час?!x");
        assert!(editor.type_char(' '));
        assert_eq!(editor.draft(), "который час?!x");
        assert!(editor.type_char('y'));
        assert_eq!(editor.draft(), "который час?!x y");
        assert_eq!(editor.raw(), "который час");
    }

    #[test]
    fn signs_accept_all_and_reject_controls_or_empty() {
        let mut editor = editor_with("слово");
        for (index, sign) in ".,!?;:".chars().enumerate() {
            assert!(editor.type_char(sign), "sign {sign:?} at {index}");
            assert_eq!(
                editor.draft(),
                format!(
                    "слово{}",
                    ".,!?;:".chars().take(index + 1).collect::<String>()
                )
            );
        }
        assert_eq!(editor.draft(), "слово.,!?;:");
        for bad in ['\t', '\n', '\r', '\u{1b}', '\u{7f}'] {
            assert!(!editor.type_char(bad), "reject control {bad:?}");
        }
        assert_eq!(editor.draft(), "слово.,!?;:");

        let mut empty = DraftEditor::new();
        for sign in ".,!?;:".chars() {
            assert!(!empty.type_char(sign), "sign {sign:?} on empty");
        }
        assert_eq!(empty.draft(), "");
    }

    #[test]
    fn delete_last_word_single() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "мы читаем");
        assert_eq!(editor.raw(), "мы читаем книгу");
    }

    #[test]
    fn delete_last_word_multiple_to_empty() {
        let mut editor = editor_with("утро день вечер");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "утро день");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "утро");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "");
        assert!(!editor.backspace());
    }

    #[test]
    fn delete_on_empty_is_noop() {
        let mut editor = DraftEditor::new();
        assert!(!editor.backspace());
        assert_eq!(editor.draft(), "");

        let mut blank = editor_with("   ");
        assert_eq!(blank.draft(), "");
        assert!(!blank.backspace());
    }

    #[test]
    fn delete_word_with_punctuation() {
        let mut editor = editor_with("доброе утро, друг!");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "доброе утро,");
    }

    #[test]
    fn append_after_delete_shows_new_word() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгу вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn punctuation_glued_to_deleted_word_stays_hidden() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert!(editor.apply_partial("мы читаем книгу,"));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгу, вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn zero_length_deleted_span_keeps_glued_punctuation_hidden() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert!(editor.apply_partial("мы читаем "));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем ,"));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем , дальше"));
        assert_eq!(editor.draft(), "мы читаем дальше");
    }

    #[test]
    fn revision_tail_without_deletions() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.apply_partial("доброе утра"));
        assert_eq!(editor.draft(), "доброе утра");
    }

    #[test]
    fn revision_rewriting_deleted_word_stays_hidden() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert!(editor.apply_partial("мы читаем книгой"));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгой вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn revision_touching_deleted_word_applied() {
        let mut editor = editor_with("доброе утро сегодня");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "доброе утро");
        assert!(editor.apply_partial("доброе утра сегодня"));
        assert_eq!(editor.draft(), "доброе утра");
        assert!(editor.apply_partial("доброе утра сегодня дома"));
        assert_eq!(editor.draft(), "доброе утра дома");
    }

    #[test]
    fn relocation_finds_deleted_word_in_changed_middle() {
        let mut editor = editor_with("мы читаем книгу ");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы листаем книгу сейчас"));
        assert_eq!(editor.draft(), "мы листаем сейчас");
    }

    #[test]
    fn backspace_erases_typed_characters_first() {
        let mut typed_only = DraftEditor::new();
        type_str(&mut typed_only, "kubernetes");
        assert!(typed_only.backspace());
        assert_eq!(typed_only.draft(), "kubernete");

        let mut editor = editor_with("привет");
        type_str(&mut editor, "kubernetes");
        assert_eq!(editor.draft(), "привет kubernetes");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "привет kubernete");
        for _ in 0.."kubernete".len() {
            assert!(editor.backspace());
        }
        assert_eq!(editor.draft(), "привет");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "");
        assert_eq!(editor.raw(), "привет");
    }

    #[test]
    fn backspace_drops_trailing_typed_whitespace_with_character() {
        let mut editor = editor_with("привет");
        type_str(&mut editor, "foo ");
        assert_eq!(editor.draft(), "привет foo");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "привет fo");
        assert!(editor.backspace());
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "привет");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "");
    }

    #[test]
    fn backspace_erases_typed_sign_before_word() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "который час");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "который");
    }

    #[test]
    fn erased_typed_text_stays_erased() {
        let mut editor = editor_with("привет");
        type_str(&mut editor, "kubernetes");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "привет kubernete");
        assert!(editor.apply_partial("привет мир"));
        assert_eq!(editor.draft(), "привет kubernete мир");
        assert_eq!(
            editor.apply_final("привет мир дома"),
            "привет kubernete мир дома"
        );
    }

    #[test]
    fn typing_after_speech_adds_one_space() {
        let mut editor = editor_with("привет");
        type_str(&mut editor, "kubernetes");
        assert_eq!(editor.draft(), "привет kubernetes");
    }

    #[test]
    fn speech_after_typing_adds_one_space() {
        let mut editor = DraftEditor::new();
        type_str(&mut editor, "hello");
        assert!(editor.apply_partial("world"));
        assert_eq!(editor.draft(), "hello world");
    }

    #[test]
    fn speech_after_typed_sign_adds_one_space() {
        let mut editor = DraftEditor::new();
        type_str(&mut editor, "hello?");
        assert!(editor.apply_partial("world"));
        assert_eq!(editor.draft(), "hello? world");
    }

    #[test]
    fn typed_sign_attaches_after_typed_space() {
        let mut editor = editor_with("привет");
        assert!(editor.type_char(' '));
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "привет?");
    }

    #[test]
    fn revision_does_not_split_word_around_typed_text() {
        let mut editor = editor_with("который ча");
        type_str(&mut editor, "foo");
        assert!(editor.apply_partial("который час, потом"));
        assert!(editor.apply_partial("который часок"));
        assert_eq!(editor.draft(), "который часок foo");
    }

    #[test]
    fn repeated_whitespace_collapses_and_edges_stay_hidden() {
        let editor = editor_with("  привет   мир  ");
        assert_eq!(editor.draft(), "привет мир");

        let mut typed = editor_with("привет");
        type_str(&mut typed, "  ");
        assert_eq!(typed.draft(), "привет");
        type_str(&mut typed, "мир");
        assert_eq!(typed.draft(), "привет мир");
    }

    #[test]
    fn repeated_spaces_collapse_at_join() {
        let mut editor = editor_with("привет");
        assert!(editor.type_char(' '));
        assert_eq!(editor.draft(), "привет");
        assert!(editor.apply_partial("привет мир"));
        assert_eq!(editor.draft(), "привет мир");
    }

    #[test]
    fn typed_word_stays_after_extension() {
        let mut editor = editor_with("привет");
        type_str(&mut editor, "kubernetes");
        assert!(editor.apply_partial("привет мир"));
        assert_eq!(editor.draft(), "привет kubernetes мир");
    }

    #[test]
    fn typed_word_stays_after_rewrite() {
        let mut editor = editor_with("доброе утро");
        type_str(&mut editor, "foo");
        assert_eq!(editor.draft(), "доброе утро foo");
        assert!(editor.apply_partial("доброе вечер"));
        assert_eq!(editor.draft(), "доброе вечер foo");
    }

    #[test]
    fn typed_word_moves_after_completed_word() {
        let mut editor = editor_with("который ча");
        type_str(&mut editor, "foo");
        assert_eq!(editor.draft(), "который ча foo");
        assert!(editor.apply_partial("который час"));
        assert_eq!(editor.draft(), "который час foo");
    }

    #[test]
    fn typed_letters_are_not_deduped() {
        let mut editor = editor_with("привет");
        assert!(editor.type_char('п'));
        assert_eq!(editor.draft(), "привет п");
        assert!(editor.apply_partial("приветп"));
        assert_eq!(editor.draft(), "приветп п");
    }

    #[test]
    fn sign_plus_continuation() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert!(editor.apply_partial("который час дня"));
        assert_eq!(editor.draft(), "который час? дня");
    }

    #[test]
    fn sign_with_trailing_space_and_continuation() {
        let mut editor = editor_with("который час ");
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(editor.apply_partial("который час дня"));
        assert_eq!(editor.draft(), "который час? дня");
    }

    #[test]
    fn revision_after_sign_applied_and_sign_kept() {
        let mut editor = editor_with("мы читали книгу вечером");
        assert!(editor.type_char('?'));
        assert!(editor.apply_partial("мы читал книгу вечером"));
        assert_eq!(editor.draft(), "мы читал книгу вечером?");
    }

    #[test]
    fn revision_with_trailing_space_sign_kept() {
        let mut editor = editor_with("мы читали книгу вечером ");
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "мы читали книгу вечером?");
        assert!(editor.apply_partial("мы читали книгу вечерам "));
        assert_eq!(editor.draft(), "мы читали книгу вечерам?");
    }

    #[test]
    fn sign_inside_unfinished_word_moves_with_word() {
        let mut editor = editor_with("который ча");
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "который ча?");
        assert!(editor.apply_partial("который час"));
        assert_eq!(editor.draft(), "который час?");
    }

    #[test]
    fn sign_deduped_when_model_adds_same_char() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert!(editor.apply_partial("который час?"));
        assert_eq!(editor.draft(), "который час?");
    }

    #[test]
    fn deleting_word_after_deduped_sign_hides_it() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert!(editor.apply_partial("который час?"));
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "который");
    }

    #[test]
    fn sign_after_delete() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.backspace());
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "доброе?");
    }

    #[test]
    fn sign_on_empty_is_noop() {
        let mut editor = DraftEditor::new();
        assert!(!editor.type_char('?'));
        assert_eq!(editor.draft(), "");

        let mut blank = editor_with("   ");
        assert!(!blank.type_char('?'));
        assert_eq!(blank.draft(), "");
    }

    #[test]
    fn final_applies_deletions() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.backspace());
        assert_eq!(editor.apply_final("доброе утро"), "доброе");
    }

    #[test]
    fn final_keeps_typed_word() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.backspace());
        type_str(&mut editor, "kubernetes");
        assert_eq!(editor.draft(), "доброе kubernetes");
        assert_eq!(editor.apply_final("доброе утро"), "доброе kubernetes");
    }

    #[test]
    fn final_empty_after_all_deleted() {
        let mut editor = editor_with("утро день");
        assert!(editor.backspace());
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "");
        assert_eq!(editor.apply_final("утро день"), "");
    }

    #[test]
    fn final_keeps_sign() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert_eq!(editor.apply_final("который час?"), "который час?");
    }

    #[test]
    fn final_ignores_revision_touching_deleted() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.backspace());
        assert_eq!(editor.apply_final("мы читаем книгу,"), "мы читаем");
    }

    #[test]
    fn final_empty_text_keeps_last_draft() {
        let mut editor = editor_with("который час");
        assert!(editor.type_char('?'));
        assert_eq!(editor.apply_final(""), "который час?");

        let mut fresh = DraftEditor::new();
        assert_eq!(fresh.apply_final(""), "");
    }

    #[test]
    fn reset_clears_state() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.backspace());
        assert!(editor.type_char('!'));
        assert_eq!(editor.draft(), "доброе!");
        editor.reset();
        assert_eq!(editor.raw(), "");
        assert_eq!(editor.draft(), "");
        assert!(!editor.backspace());
        assert!(editor.apply_partial("новое утро"));
        assert_eq!(editor.draft(), "новое утро");
    }

    #[test]
    fn apply_partial_rejects_empty_and_unchanged() {
        let mut editor = DraftEditor::new();
        assert!(!editor.apply_partial(""));
        assert!(!editor.apply_partial(""));
        assert!(editor.apply_partial("текст"));
        assert!(!editor.apply_partial("текст"));
        assert!(!editor.apply_partial(""));
        assert_eq!(editor.raw(), "текст");
        assert_eq!(editor.draft(), "текст");
    }

    #[test]
    fn char_indices_handle_multibyte_cyrillic() {
        let mut editor = editor_with("тёплый вечер");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "тёплый");
        assert!(editor.apply_partial("тёплый вечер дома"));
        assert_eq!(editor.draft(), "тёплый дома");
        assert!(editor.type_char('?'));
        assert_eq!(editor.draft(), "тёплый дома?");
        assert_eq!(editor.apply_final("тёплый вечер дома"), "тёплый дома?");
    }

    #[test]
    fn shrinking_revision_with_deleted_span_does_not_panic() {
        let mut editor = editor_with("один два три четыре");
        assert!(editor.backspace());
        assert_eq!(editor.draft(), "один два три");
        assert!(editor.apply_partial("один два"));
        assert_eq!(editor.draft(), "один два");
    }
}
