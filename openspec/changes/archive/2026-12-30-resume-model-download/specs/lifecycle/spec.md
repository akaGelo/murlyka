# Spec Delta

## MODIFIED Requirements

### Requirement: Download state
In `download` the window MUST show model download progress in megabytes and percent. A download or checksum failure MUST keep the session in `download` with an explanation and a retry action. Retrying MUST continue an interrupted file from the bytes already saved instead of starting over. Leaving `download` MUST require every model file downloaded and SHA256 verified.

#### Scenario: Progress shown
- **WHEN** model files are downloading
- **THEN** the window shows downloaded megabytes and percent

#### Scenario: Failure and retry
- **WHEN** the download or checksum verification fails
- **THEN** the session stays in `download` with an error and a retry action, and an interrupted download keeps its partial file

#### Scenario: Retry resumes the interrupted file
- **WHEN** the download is retried after a failure or the app is relaunched with a partial file present
- **THEN** the incomplete file continues from the bytes already saved and only the missing bytes are downloaded

#### Scenario: Server ignores the byte range
- **WHEN** the server responds with the whole file instead of the remaining bytes
- **THEN** the partial file is replaced and the file downloads from the start without duplicating data

#### Scenario: Partial file cannot be resumed
- **WHEN** a saved partial file is longer than expected or the completed file fails SHA256 verification
- **THEN** the partial file is discarded and the file downloads again from the start, either in the same attempt for an oversized partial or on the next retry after a checksum mismatch

#### Scenario: Verified download
- **WHEN** every model file is downloaded and its SHA256 matches
- **THEN** the session leaves `download`
