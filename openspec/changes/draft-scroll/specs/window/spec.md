# Spec Delta

## ADDED Requirements

### Requirement: Draft follows the latest text
While recording, when the draft overflows the visible area and the view is at the end, draft updates MUST scroll the draft smoothly so the newest lines stay visible. Manual wheel scrolling up MUST pause following until the user scrolls back to the end; an empty draft MUST reset the scroll to the top.

#### Scenario: Growing draft keeps the end visible
- **WHEN** the live draft grows past the draft viewport while the view is at the end
- **THEN** the view scrolls smoothly so the newest lines remain visible

#### Scenario: Deletion keeps the end visible
- **WHEN** Backspace shortens an overflowing draft while the view is at the end
- **THEN** the view follows the new end of the draft

#### Scenario: Manual scroll pauses following
- **WHEN** the user scrolls the draft up with the mouse wheel and a new partial arrives
- **THEN** the earlier text stays in place and the view does not jump to the end

#### Scenario: Returning to the end resumes following
- **WHEN** the user scrolls the draft back to the end and the draft updates again
- **THEN** the view follows the newest lines again

#### Scenario: Empty draft resets to top
- **WHEN** the draft becomes empty
- **THEN** the draft scroll position is at the top

### Requirement: Draft overflow affordance
When the draft overflows the visible area, the record view MUST show a thin scrollbar at the right edge of the draft that reflects the current scroll position, and MUST keep bottom padding so the last line is not flush against or clipped by the Backspace hint. The scrollbar MUST be hidden when the draft fits.

#### Scenario: Scrollbar appears on overflow
- **WHEN** the draft is taller than the draft viewport
- **THEN** a thin scrollbar appears at the right edge of the draft and moves with scrolling

#### Scenario: Scrollbar hidden when draft fits
- **WHEN** the draft is shorter than the draft viewport
- **THEN** no scrollbar is shown

#### Scenario: Last line clears the Backspace hint
- **WHEN** the end of an overflowing draft is visible
- **THEN** the last line is fully visible with a gap above the Backspace hint
