# streaming-draft Specification

## Purpose

Live offline transcription of microphone audio into a streaming draft: cumulative partial text while speaking, early audio kept until the model is ready, and a final flush.

## Requirements

### Requirement: Live streaming partial draft
While the session is in `record.listening`, recognition MUST consume audio in 640 ms blocks (10 240 samples at 16 kHz) and cumulative partials MUST carry recognized text in order, never emptying it. During active typing, visible partial merges MUST wait for a short pause while capture and recognition keep running. Punctuation, capitalization and digits MUST come from the model. Russian and English MUST be handled in one stream without a language switch.

#### Scenario: Partial updates per block
- **WHEN** 640 ms of speech audio is fed to the recognizer
- **THEN** the draft reflects the latest cumulative recognized text

#### Scenario: RU, EN and mixed speech in one stream
- **WHEN** speech contains Russian, English or both
- **THEN** recognition uses the same stream with model punctuation, capitalization and digits and no language switch

### Requirement: Early audio reaches recognition
When the session enters `record.preparing`, recording and model loading run together and early audio is buffered in memory. When the model becomes ready, buffered audio MUST be fed to the recognizer in capture order before live audio, so the first words are not lost, and the session MUST move to `record.listening`.

#### Scenario: Speech before the model is ready
- **WHEN** the user speaks while the model is still loading and the model then becomes ready
- **THEN** the buffered speech is recognized in order and appears in the draft

#### Scenario: Model load failure
- **WHEN** the model cannot be loaded
- **THEN** the session moves to `error` with an explanation and a retry action

### Requirement: Final text on finalization
When finishing is requested, the recognizer MUST be flushed with all remaining buffered audio and its final text MUST be produced from the complete captured session. The session MUST use that final text for insertion.

#### Scenario: Trailing audio is included
- **WHEN** finishing is requested after an arbitrary number of captured samples
- **THEN** the final text includes the trailing audio beyond the last full 640 ms block

### Requirement: Offline and private recognition
Recognition MUST run fully offline on the CPU. Audio samples and recognized text MUST NOT be written to disk or to logs.

#### Scenario: No network during recognition
- **WHEN** recognition runs on captured audio
- **THEN** no network request is made

#### Scenario: Nothing persisted
- **WHEN** audio is recognized during a session
- **THEN** no audio file and no transcript file or log line is created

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
