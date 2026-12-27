# editing Specification

## Purpose

User edits over the live streaming draft: removing words, adding punctuation signs and keeping those edits stable while the recognizer updates its partial text.

## Requirements

### Requirement: Backspace deletes the last word
Pressing Backspace MUST delete the last word of the visible draft, including punctuation attached to it and any sign typed by the user. On an empty draft it MUST do nothing. Deleting words one by one MUST be able to empty the draft.

#### Scenario: Delete the last word
- **WHEN** Backspace is pressed in a non-empty draft
- **THEN** the last word and its trailing punctuation disappear from the draft

#### Scenario: Delete until empty
- **WHEN** Backspace is pressed repeatedly
- **THEN** each press removes one word and an empty draft is reached

#### Scenario: Delete on empty draft is ignored
- **WHEN** Backspace is pressed while the draft is empty
- **THEN** nothing changes

### Requirement: Punctuation keys append signs
Typing one of `.,!?;:` MUST append that sign to the end of a non-empty draft. Typing the sign that is already the last character MUST be ignored; other characters MUST be ignored; an empty draft MUST ignore signs.

#### Scenario: Append a sign
- **WHEN** `?` is typed in a non-empty draft
- **THEN** the draft ends with `?`

#### Scenario: Repeated sign ignored
- **WHEN** the same sign is typed again at the end of the draft
- **THEN** the draft is unchanged

#### Scenario: Invalid or empty input ignored
- **WHEN** a non-punctuation character is typed or the draft is empty
- **THEN** the draft is unchanged

### Requirement: Edits survive partial updates
User deletions and inserted signs MUST survive every recognizer partial update. Extending the partial, revising its tail, or appending punctuation to a deleted fragment MUST NOT bring deleted text back. Revisions of visible text MUST be shown; inserted signs MUST stay with the text, move when the model completes the unfinished word, and MUST NOT duplicate a sign the model itself places at the same position.

#### Scenario: Deleted word stays hidden after extension
- **WHEN** a word is deleted and the recognizer extends the partial with a new word
- **THEN** the draft shows the new word without the deleted one

#### Scenario: Deleted word stays hidden after rewrite
- **WHEN** a word is deleted and the recognizer rewrites that word in the next partial
- **THEN** the rewritten fragment stays hidden

#### Scenario: Punctuation attached to deleted word stays hidden
- **WHEN** a word is deleted and the next partial appends punctuation to that word
- **THEN** the punctuation stays hidden with the word and later words still appear

#### Scenario: Visible revision is shown
- **WHEN** the recognizer revises text that was not deleted
- **THEN** the draft shows the revised text

#### Scenario: Sign survives revision and follows the word
- **WHEN** a sign was typed after an unfinished word and the recognizer completes that word
- **THEN** the sign stays after the completed word

#### Scenario: Sign is not duplicated
- **WHEN** the model itself adds the same sign at the end the user already typed it
- **THEN** the draft shows a single sign

### Requirement: Final text reflects edits
When the final text arrives, the same reconciliation MUST be applied and the visible final draft returned: deletions and inserted signs included, placeholder text excluded.

#### Scenario: Final keeps deletions and signs
- **WHEN** the final text arrives after user deletions and an inserted sign
- **THEN** the returned text excludes deleted words and keeps the sign

#### Scenario: All words deleted
- **WHEN** every word was deleted before the final text arrives
- **THEN** the returned text is empty
