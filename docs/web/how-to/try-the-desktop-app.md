# Try the desktop app

The desktop app is the window meant for real maps once the encryption has been
reviewed: it draws the map as a graph, lets you edit it with forms, evaluates
scenarios as you change them, and opens and saves the same files as the command
line. Unlike the [preview](try-the-desktop-preview.md), it has no web view, so
it can clear passwords and decrypted maps from memory.

!!! warning "Fictional maps only, for now"
    The app is in development and the encryption has not been independently
    reviewed. Use invented names such as `test-email` and `test-phone`.

## Install it on Linux

Each change to the app on `main` builds a Flatpak bundle:

1. Open a recent successful run of the
   [Package (Flatpak, egui app) workflow](https://github.com/onyks-os/OpSecMap/actions/workflows/package-flatpak-app.yml).
2. Download the `opsecmap-app-flatpak` artifact, a ZIP file, and extract it.
3. Install the bundle; Flatpak fetches the Freedesktop runtime from Flathub if
   it is missing:

    ```sh
    flatpak install --user ./opsecmap-app-0.1.0.flatpak
    ```

4. Start **OpSecMap** from the applications menu, or run
   `flatpak run io.github.onyks_os.OpSecMap.App`.

To remove it: `flatpak uninstall --user io.github.onyks_os.OpSecMap.App`.

The app runs in Flatpak's sandbox with no access to your files: when you open
or save a map, the system's file dialog grants access to that one file only.
To build it from source instead, see
[`app/README.md`](https://github.com/onyks-os/OpSecMap/blob/main/app/README.md).

## A first map in five minutes

1. Under **Resources**, add `test-email`, `test-phone`, `test-password-store`
   and `test-recovery-sheet`, each with any label.
2. Under **Routes**, add `email-login`: it reaches `test-email` and needs all of
   `test-password-store` and `test-phone`.
3. Add `email-recovery`: it reaches `test-email` and needs `test-recovery-sheet`.
   The graph now shows two routes into `test-email`: they are alternatives.
4. Under **Scenario**, mark `test-password-store` and `test-recovery-sheet` as
   *available at start* and `test-phone` as *lost*. You can also click a
   resource in the graph: each click moves it to the next role.
5. The **Result** says `test-email` is accessible via `email-recovery`, and
   lists `email-login` as blocked by the missing phone. The graph shows the
   same with icons; the text and the icons never rely on color alone.

The **File** menu has **Save encrypted…**, which asks where to save and then
for a password twice, and **Export as plain JSON…**, which writes the same map
as readable text, not encrypted. Files open in the command line and in the
preview, and the other way round. If the map has unsaved changes, opening
another one or starting a new one asks first.

## Use it from the keyboard

Every action is a button, menu or form field reachable with the Tab key, and
screen readers such as Orca read them through AccessKit. The graph's resources
can be clicked, but the **Resources**, **Routes**, **Scenario** and **Result**
sections hold the same information as text.

## Tell us what you found

[Open a feedback issue](https://github.com/onyks-os/OpSecMap/issues/new?template=preview_feedback.yml)
and say you used the desktop app. Describe what you did with fictional
resources: never post a real map, a screenshot of one, or a password. A
vulnerability goes through the private channel in the
[security policy](https://github.com/onyks-os/OpSecMap/blob/main/SECURITY.md)
instead.
