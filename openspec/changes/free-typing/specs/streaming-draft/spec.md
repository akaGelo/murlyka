# Spec Delta

## MODIFIED Requirements

### Requirement: Live streaming partial draft
While the session is in `record.listening`, recognition MUST consume audio in 640 ms blocks (10 240 samples at 16 kHz) and cumulative partials MUST carry recognized text in order, never emptying it. During active typing, visible partial merges MUST wait for a short pause while capture and recognition keep running. Punctuation, capitalization and digits MUST come from the model. Russian and English MUST be handled in one stream without a language switch.

#### Scenario: Partial updates per block
- **WHEN** 640 ms of speech audio is fed to the recognizer
- **THEN** the draft reflects the latest cumulative recognized text

#### Scenario: RU, EN and mixed speech in one stream
- **WHEN** speech contains Russian, English or both
- **THEN** recognition uses the same stream with model punctuation, capitalization and digits and no language switch

## ADDED Requirements

### Requirement: Typing does not stop listening
While the user is typing, microphone capture and recognition MUST keep running. Partials that arrive during active typing MUST be held without changing the visible draft; after a short pause only the latest cumulative partial MUST be merged after the typed text. Finishing from typing MUST produce the final text from the complete captured audio including speech spoken while typing.

#### Scenario: Listening continues while typing
- **WHEN** the user types while speech continues
- **THEN** audio capture and recognition keep running and the visible draft does not merge new partials yet

#### Scenario: Latest partial merges after typing pause
- **WHEN** several partials arrived during typing and the user stops typing for the pause
- **THEN** the latest cumulative partial is merged after the typed text and earlier partials do not replace it

#### Scenario: Speech during typing reaches final
- **WHEN** the user types while speaking and then presses Enter
- **THEN** the final text includes the speech captured during typing and the typed text
