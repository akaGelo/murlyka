# Spec Delta

## ADDED Requirements

### Requirement: Focus returns on close
On X11 the app MUST remember which window had input focus before the murlyka window took it and MUST return focus to that window when the window closes or hides, so the keyboard keeps working after Esc, finish or an exit. If that window is gone, focus MUST fall back to a usable X state (pointer root), never to no window. Other platforms MUST rely on native focus handling.

#### Scenario: Esc returns focus
- **WHEN** Esc cancels the session while the murlyka window holds X11 focus
- **THEN** the previously focused window has input focus again and receives subsequent keys

#### Scenario: Finish returns focus
- **WHEN** the recording finishes and the window hides
- **THEN** input focus returns to the previously focused window

#### Scenario: Abrupt window loss leaves usable focus
- **WHEN** the murlyka window disappears while it holds X11 focus without a graceful restore
- **THEN** X11 reverts focus to pointer root instead of no window, so a window under the pointer receives keys

#### Scenario: Other platforms use native focus
- **WHEN** the window closes on Windows or macOS
- **THEN** focus is handled by the native window manager and the X11 helper is a no-op

### Requirement: Reliable initial focus
The app MUST keep requesting X11 keyboard focus for the popup on each tick until X11 accepts the request after the window is mapped, and MUST NOT take focus again once it has been acquired.

#### Scenario: Focus retried until the window is mapped
- **WHEN** the first focus request fails because the popup is not mapped yet
- **THEN** the app retries on later ticks and the popup gets keyboard focus once mapped

#### Scenario: Focus is not stolen back
- **WHEN** the popup already acquired focus and the user clicks another window
- **THEN** the app does not move focus back to itself on subsequent ticks
