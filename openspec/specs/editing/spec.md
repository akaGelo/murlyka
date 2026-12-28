# editing Specification

## Purpose

User edits over the live streaming draft: removing words, adding punctuation signs and keeping those edits stable while the recognizer updates its partial text.

## Requirements

### Requirement: Backspace deletes the last word
Pressing Backspace when the visible draft ends with recognized speech MUST delete the last word of the visible draft, including punctuation attached to it. On an empty draft it MUST do nothing. Deleting words one by one MUST be able to empty the draft.

#### Scenario: Delete the last word
- **WHEN** Backspace is pressed in a non-empty draft ending with recognized speech
- **THEN** the last word and its trailing punctuation disappear from the draft

#### Scenario: Delete until empty
- **WHEN** Backspace is pressed repeatedly
- **THEN** each press removes one word and an empty draft is reached

#### Scenario: Delete on empty draft is ignored
- **WHEN** Backspace is pressed while the draft is empty
- **THEN** nothing changes

### Requirement: Punctuation keys append signs
Typing one of `.,!?;:` MUST append that sign to the end of a non-empty draft unless it is already the last character, which MUST be ignored. An empty draft MUST ignore signs. Other printable characters follow the typing requirement.

#### Scenario: Append a sign
- **WHEN** `?` is typed in a non-empty draft
- **THEN** the draft ends with `?`

#### Scenario: Repeated sign ignored
- **WHEN** the same sign is typed again at the end of the draft
- **THEN** the draft is unchanged

#### Scenario: Invalid or empty input ignored
- **WHEN** a sign is typed while the draft is empty or a control character is typed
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
When the final text arrives, the same reconciliation MUST be applied and the visible final draft returned: deletions, typed text and inserted signs included, placeholder text excluded.

#### Scenario: Final keeps deletions and signs
- **WHEN** the final text arrives after user deletions and an inserted sign
- **THEN** the returned text excludes deleted words and keeps the sign

#### Scenario: Final keeps typed words
- **WHEN** the final text arrives after the user typed a word into the draft
- **THEN** the returned text contains the typed word in its place

#### Scenario: All words deleted
- **WHEN** every word was deleted before the final text arrives
- **THEN** the returned text is empty

### Requirement: Any printable character can be typed
Any printable character other than Space MUST append to the end of the draft, including an empty draft. Space MUST append a space only when the draft is non-empty. Control characters MUST be ignored. Typed characters MUST be appended at the draft end with no cursor or in-middle editing.

#### Scenario: Type a letter into an empty draft
- **WHEN** a letter is typed while the draft is empty
- **THEN** the draft contains that letter

#### Scenario: Type words with spaces
- **WHEN** `hello world` is typed character by character
- **THEN** the draft shows `hello world`

#### Scenario: Space on empty draft ignored
- **WHEN** Space is pressed while the draft is empty
- **THEN** the draft stays empty

#### Scenario: Control characters ignored
- **WHEN** a control character is typed
- **THEN** the draft is unchanged

### Requirement: Backspace erases typed characters first
When the last visible character was typed by the user, Backspace MUST erase that character together with any typed whitespace after it; repeated presses MUST erase typed text character by character. When no typed text remains at the end, Backspace deletes the last recognized word. Erased typed text MUST NOT return.

#### Scenario: Erase a typed character
- **WHEN** the user typed `kubernetes` and presses Backspace once
- **THEN** the draft ends with `kubernete`

#### Scenario: Erase a typed word character by character
- **WHEN** Backspace is pressed repeatedly on typed text
- **THEN** each press removes one typed character and then falls through to recognized words

#### Scenario: Fall through to recognized word
- **WHEN** all trailing typed text was erased and a recognized word is at the end
- **THEN** the next Backspace deletes that word

#### Scenario: Erased typed text stays erased
- **WHEN** a typed character was erased and a recognizer partial or the final text arrives
- **THEN** the erased character does not reappear

### Requirement: Typed text survives partial updates
Typed text MUST survive every recognizer partial update and the final text. Extending the partial, revising its tail or replacing it MUST NOT drop typed characters or split a completed word; typed text anchored to a word that completes moves after the completed word.

#### Scenario: Typed word stays after extension
- **WHEN** the user typed a word and the recognizer extends its partial with more speech
- **THEN** the draft still shows the typed word followed by the new speech

#### Scenario: Typed word stays after rewrite
- **WHEN** the user typed a word and the recognizer replaces the revised partial tail
- **THEN** the typed word remains in the draft

#### Scenario: Typed word moves after a completed word
- **WHEN** the recognizer completes the unfinished word at which the user typed text
- **THEN** the completed word comes first and the typed text follows it

### Requirement: Typed text joins speech cleanly
Typed words MUST NOT run into recognized text: when typed text meets recognized text without whitespace, exactly one space MUST separate them. A typed punctuation sign MUST stay attached to the preceding text, and the model spelling the same sign at that position MUST NOT duplicate it. Leading and trailing whitespace MUST remain hidden and repeated whitespace MUST collapse.

#### Scenario: Typing after speech
- **WHEN** the draft ends with a recognized word and the user types a word without pressing Space first
- **THEN** the draft shows one space between the recognized and the typed word

#### Scenario: Speech after typing
- **WHEN** the draft ends with a typed word and the recognizer adds a new word
- **THEN** the draft shows one space between the typed and the recognized word

#### Scenario: Repeated spaces collapse
- **WHEN** a typed space meets a whitespace from the recognizer at the join
- **THEN** the draft shows a single space

#### Scenario: Sign stays attached
- **WHEN** a punctuation sign is typed after a recognized word
- **THEN** the sign appears immediately after the word with no space
