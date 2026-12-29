# Design

## Context

The download and error screens are rendered by `render_download_screen` and
`render_error_screen` in `crates/murlyka/src/window.rs`. Neither screen shows
the footer hints (the footer is visible only for recording, no-mic and
insertion-failure states), and the error screen has only the primary retry
button. Escape already cancels every non-closed session state and exits via
`Effect::Exit`, so the button does not need new lifecycle transitions.

## UI layout

Download progress screen (after):

```
        [cat]
   ПЕРВЫЙ ЗАПУСК
  Учусь слушать
  Скачиваю слух… 259 МБ
  ▓▓▓▓▓░░░░░░░  42%
  можно не смотреть — я мурлыкну…
           [ Позже ]        <- secondary button, centered
```

Error screen (after):

```
        (cloud)
   Слух не скачался
  Не удалось загрузить модель…
   [ Попробовать снова ] [ Позже ]
```

Before both screens had no «Позже» action; the error screen only had
«Попробовать снова».

## Implementation

- Add `click_later` next to the other click handlers:
  `self.run_session(window, cx, |session| session.press(Key::Escape));`
  followed by `self.finish_click(window, cx);`.
- In `render_download_screen`, add a centered secondary button
  `button("Позже", false, theme, &self.fonts)` with id `download-later` after
  the fine note.
- In `render_error_screen`, add the same secondary button with id `error-later`
  to the existing `button_row()` after «Попробовать снова».
- Use the secondary button style so retry/recheck remains the primary action.
- Exiting through this button follows the existing `Session::press(Key::Escape)`
  path; the active download thread is abandoned with the process and leftover
  `.part` files are removed on the next launch as before.

## Tests

The existing session/lifecycle tests already cover Escape cancelling every
non-closed state, including failed download and error. The window change is
presentation wiring; manual verification on the Mac build checks both buttons
close the window.
