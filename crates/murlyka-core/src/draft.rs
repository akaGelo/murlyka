//! Live dictation draft: user deletions and inserted signs over the raw partial.
//!
//! Deleted spans and insertions use character (Unicode scalar value) indices
//! into the raw model text, so multi-byte Cyrillic text is never sliced by bytes.

/// Source of one visible draft character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    /// Character at this character index in the raw model text.
    Raw(usize),
    /// Sign at this index in [`DraftEditor::inserted`].
    Ins(usize),
}

/// Pure live-draft editor over the recognizer's cumulative partial text.
#[derive(Debug, Clone, Default)]
pub struct DraftEditor {
    raw: String,
    deleted: Vec<(usize, usize)>,
    inserted: Vec<(usize, char)>,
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

    /// Visible draft: raw text minus deletions plus insertions, trimmed at the end.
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
        raw_empty && self.inserted.iter().all(|&(_, ch)| ch.is_whitespace())
    }

    /// Deletes the last word of the visible draft, including attached signs.
    ///
    /// Returns `false` when the draft has no non-whitespace character.
    pub fn delete_last_word(&mut self) -> bool {
        let (draft, mapping) = self.render();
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
            }
        }

        if !ins_indices.is_empty() {
            let inserted = std::mem::take(&mut self.inserted);
            self.inserted = inserted
                .into_iter()
                .enumerate()
                .filter(|(index, _)| !ins_indices.contains(index))
                .map(|(_, entry)| entry)
                .collect();
        }
        if has_raw {
            self.add_deleted(raw_min, raw_max.saturating_add(1));
        }
        true
    }

    /// Appends a punctuation sign (`.`, `,`, `!`, `?`, `;` or `:`) to the draft.
    ///
    /// Returns `false` for other characters, an empty draft, or a draft that
    /// already ends with the same sign.
    pub fn add_sign(&mut self, sign: char) -> bool {
        if !is_sign(sign) {
            return false;
        }
        let (draft, mapping) = self.render();
        if draft.is_empty() || draft.ends_with(sign) {
            return false;
        }
        let offset = match mapping.last() {
            None => return false,
            Some(Source::Ins(index)) => match self.inserted.get(*index) {
                Some(&(offset, _)) => offset,
                None => return false,
            },
            Some(Source::Raw(index)) => index + 1,
        };
        self.inserted.push((offset, sign));
        true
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

    /// Moves a sign written inside an unfinished word past the completed word.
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
        for (offset, _) in &mut self.inserted {
            if *offset == old.len() {
                *offset = word_end;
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

        for (offset, _) in &mut self.inserted {
            if *offset <= prefix {
                continue;
            }
            if *offset >= old_mid_end && suffix > 0 {
                *offset = shift(*offset);
            } else {
                *offset = (*offset).min(new_len);
            }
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

    /// Renders the draft text and the source of each visible character.
    fn render(&self) -> (String, Vec<Source>) {
        let items = self.visible_items();
        let text: String = items.iter().map(|&(_, ch)| ch).collect();
        let trimmed = text.trim_end();
        let visible = trimmed.chars().count();
        let mapping = items
            .iter()
            .take(visible)
            .map(|&(source, _)| source)
            .collect();
        (trimmed.to_owned(), mapping)
    }

    /// Walks the raw text once, applying deletions, insertions and whitespace collapsing.
    fn visible_items(&self) -> Vec<(Source, char)> {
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

        let mut insertions_at: Vec<Vec<(usize, char)>> = vec![Vec::new(); raw.len() + 1];
        for (index, &(offset, sign)) in self.inserted.iter().enumerate() {
            if let Some(bucket) = insertions_at.get_mut(offset) {
                bucket.push((index, sign));
            }
        }

        let mut items = Vec::new();
        let mut prev_raw: Option<usize> = None;
        let mut prev_whitespace = false;
        for index in 0..=raw.len() {
            for &(ins_index, sign) in &insertions_at[index] {
                if raw_has_sign_at(&raw, &deleted, index, sign) {
                    continue;
                }
                items.push((Source::Ins(ins_index), sign));
                prev_raw = None;
                prev_whitespace = sign.is_whitespace();
            }
            if index == raw.len() {
                break;
            }
            if deleted[index] {
                continue;
            }
            let ch = raw[index];
            // Collapse spaces separated only by a deleted span into one.
            if ch.is_whitespace()
                && prev_whitespace
                && prev_raw.is_some_and(|prev| prev + 1 < index)
            {
                continue;
            }
            items.push((Source::Raw(index), ch));
            prev_raw = Some(index);
            prev_whitespace = ch.is_whitespace();
        }
        items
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

    #[test]
    fn is_empty_matches_draft_and_tracks_edits() {
        let blank = editor_with("   ");
        assert_eq!(blank.is_empty(), blank.draft().is_empty());
        assert!(blank.is_empty());

        let mut editor = editor_with("утро");
        assert!(!editor.is_empty());
        assert!(editor.add_sign('.'));
        assert!(!editor.is_empty());
        assert!(editor.delete_last_word());
        assert_eq!(editor.is_empty(), editor.draft().is_empty());
        assert!(editor.is_empty());
    }

    #[test]
    fn delete_last_word_single() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "мы читаем");
        assert_eq!(editor.raw(), "мы читаем книгу");
    }

    #[test]
    fn delete_last_word_multiple_to_empty() {
        let mut editor = editor_with("утро день вечер");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "утро день");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "утро");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "");
        assert!(!editor.delete_last_word());
    }

    #[test]
    fn delete_on_empty_is_noop() {
        let mut editor = DraftEditor::new();
        assert!(!editor.delete_last_word());
        assert_eq!(editor.draft(), "");

        let mut blank = editor_with("   ");
        assert_eq!(blank.draft(), "");
        assert!(!blank.delete_last_word());
    }

    #[test]
    fn delete_word_with_punctuation() {
        let mut editor = editor_with("доброе утро, друг!");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "доброе утро,");
    }

    #[test]
    fn append_after_delete_shows_new_word() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгу вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn punctuation_glued_to_deleted_word_stays_hidden() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.delete_last_word());
        assert!(editor.apply_partial("мы читаем книгу,"));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгу, вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn zero_length_deleted_span_keeps_glued_punctuation_hidden() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.delete_last_word());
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
        assert!(editor.delete_last_word());
        assert!(editor.apply_partial("мы читаем книгой"));
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы читаем книгой вслух"));
        assert_eq!(editor.draft(), "мы читаем вслух");
    }

    #[test]
    fn revision_touching_deleted_word_applied() {
        let mut editor = editor_with("доброе утро сегодня");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "доброе утро");
        assert!(editor.apply_partial("доброе утра сегодня"));
        assert_eq!(editor.draft(), "доброе утра");
        assert!(editor.apply_partial("доброе утра сегодня дома"));
        assert_eq!(editor.draft(), "доброе утра дома");
    }

    #[test]
    fn relocation_finds_deleted_word_in_changed_middle() {
        let mut editor = editor_with("мы читаем книгу ");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "мы читаем");
        assert!(editor.apply_partial("мы листаем книгу сейчас"));
        assert_eq!(editor.draft(), "мы листаем сейчас");
    }

    #[test]
    fn add_sign_and_repeat() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(!editor.add_sign('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(editor.add_sign('!'));
        assert_eq!(editor.draft(), "который час?!");
        assert!(!editor.add_sign('x'));
        assert!(!editor.add_sign(' '));
        assert_eq!(editor.draft(), "который час?!");
        assert_eq!(editor.raw(), "который час");
    }

    #[test]
    fn add_sign_accepts_all_signs_and_rejects_others() {
        let mut editor = editor_with("слово");
        for (index, sign) in ['.', ',', '!', '?', ';', ':'].into_iter().enumerate() {
            assert!(editor.add_sign(sign), "sign {sign:?} at {index}");
            assert_eq!(
                editor.draft(),
                format!(
                    "слово{}",
                    ".,!?;:".chars().take(index + 1).collect::<String>()
                )
            );
        }
        assert_eq!(editor.draft(), "слово.,!?;:");
        for bad in ['x', ' ', '0', 'а', '—', '…', '\t'] {
            assert!(!editor.add_sign(bad), "reject {bad:?}");
        }
        assert_eq!(editor.draft(), "слово.,!?;:");

        let mut empty = DraftEditor::new();
        for sign in ['.', ',', '!', '?', ';', ':'] {
            assert!(!empty.add_sign(sign));
        }
        assert_eq!(empty.draft(), "");
    }

    #[test]
    fn add_sign_after_delete() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.delete_last_word());
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "доброе?");
    }

    #[test]
    fn add_sign_on_empty_is_noop() {
        let mut editor = DraftEditor::new();
        assert!(!editor.add_sign('?'));
        assert_eq!(editor.draft(), "");

        let mut blank = editor_with("   ");
        assert!(!blank.add_sign('?'));
        assert_eq!(blank.draft(), "");
    }

    #[test]
    fn sign_plus_continuation() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert!(editor.apply_partial("который час дня"));
        assert_eq!(editor.draft(), "который час? дня");
    }

    #[test]
    fn sign_with_trailing_space_and_continuation() {
        let mut editor = editor_with("который час ");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "который час?");
        assert!(editor.apply_partial("который час дня"));
        assert_eq!(editor.draft(), "который час? дня");
    }

    #[test]
    fn revision_after_sign_applied_and_sign_kept() {
        let mut editor = editor_with("мы читали книгу вечером");
        assert!(editor.add_sign('?'));
        assert!(editor.apply_partial("мы читал книгу вечером"));
        assert_eq!(editor.draft(), "мы читал книгу вечером?");
    }

    #[test]
    fn revision_with_trailing_space_sign_kept() {
        let mut editor = editor_with("мы читали книгу вечером ");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "мы читали книгу вечером?");
        assert!(editor.apply_partial("мы читали книгу вечерам "));
        assert_eq!(editor.draft(), "мы читали книгу вечерам?");
    }

    #[test]
    fn sign_inside_unfinished_word_moves_with_word() {
        let mut editor = editor_with("который ча");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "который ча?");
        assert!(editor.apply_partial("который час"));
        assert_eq!(editor.draft(), "который час?");
    }

    #[test]
    fn sign_deduped_when_model_adds_same_char() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert!(editor.apply_partial("который час?"));
        assert_eq!(editor.draft(), "который час?");
    }

    #[test]
    fn backspace_deletes_word_with_inserted_sign() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "который");
    }

    #[test]
    fn final_applies_deletions() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.delete_last_word());
        assert_eq!(editor.apply_final("доброе утро"), "доброе");
    }

    #[test]
    fn final_empty_after_all_deleted() {
        let mut editor = editor_with("утро день");
        assert!(editor.delete_last_word());
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "");
        assert_eq!(editor.apply_final("утро день"), "");
    }

    #[test]
    fn final_keeps_sign() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.apply_final("который час?"), "который час?");
    }

    #[test]
    fn final_ignores_revision_touching_deleted() {
        let mut editor = editor_with("мы читаем книгу");
        assert!(editor.delete_last_word());
        assert_eq!(editor.apply_final("мы читаем книгу,"), "мы читаем");
    }

    #[test]
    fn final_empty_text_keeps_last_draft() {
        let mut editor = editor_with("который час");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.apply_final(""), "который час?");

        let mut fresh = DraftEditor::new();
        assert_eq!(fresh.apply_final(""), "");
    }

    #[test]
    fn reset_clears_state() {
        let mut editor = editor_with("доброе утро");
        assert!(editor.delete_last_word());
        assert!(editor.add_sign('!'));
        editor.reset();
        assert_eq!(editor.raw(), "");
        assert_eq!(editor.draft(), "");
        assert!(!editor.delete_last_word());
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
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "тёплый");
        assert!(editor.apply_partial("тёплый вечер дома"));
        assert_eq!(editor.draft(), "тёплый дома");
        assert!(editor.add_sign('?'));
        assert_eq!(editor.draft(), "тёплый дома?");
        assert_eq!(editor.apply_final("тёплый вечер дома"), "тёплый дома?");
    }

    #[test]
    fn shrinking_revision_with_deleted_span_does_not_panic() {
        let mut editor = editor_with("один два три четыре");
        assert!(editor.delete_last_word());
        assert_eq!(editor.draft(), "один два три");
        assert!(editor.apply_partial("один два"));
        assert_eq!(editor.draft(), "один два");
    }
}
