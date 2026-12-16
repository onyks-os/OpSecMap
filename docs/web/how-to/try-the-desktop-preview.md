# Try the desktop preview

The desktop preview is a window over the same library as the command line: it
draws the map as a graph, lets you edit it with forms and evaluates scenarios.
It is meant for **testers and fictional maps only**.

!!! warning "Fictional maps only"
    The encryption has not been independently reviewed, and the preview runs
    its interface in a web view, which keeps copies of what you type, the
    password included, in memory it cannot clear
    ([ADR 0003](https://github.com/onyks-os/OpSecMap/blob/main/docs/decisions/0003-a-tauri-preview-first-then-an-egui-desktop-app.md)).
    Use invented names such as `test-email` and `test-phone`.

## Install it on Linux

Each run of the `CI` workflow on GitHub builds a `.deb` package for Debian,
Ubuntu and derivatives:

1. Open a recent successful run of the
   [CI workflow](https://github.com/onyks-os/OpSecMap/actions/workflows/ci.yml)
   on `main`.
2. Download the `opsecmap-preview-linux` artifact, a ZIP file, and extract it.
3. Install the package; `apt` also installs WebKitGTK if it is missing:

    ```sh
    sudo apt install "./OpSecMap Preview_0.1.0_amd64.deb"
    ```

4. Start **OpSecMap Preview** from the applications menu, or run
   `opsecmap-desktop`.

To remove it: `sudo apt remove op-sec-map-preview`.

On other distributions, build it from source as described in
[`desktop/README.md`](https://github.com/onyks-os/OpSecMap/blob/main/desktop/README.md).
Windows and macOS builds are not offered yet.

## A first map in five minutes

1. Under **Resources**, add `test-email`, `test-phone`, `test-password-store`
   and `test-recovery-sheet`, each with any label.
2. Under **Routes**, add `email-login`: it reaches `test-email` and needs all of
   `test-password-store` and `test-phone`.
3. Add `email-recovery`: it reaches `test-email` and needs `test-recovery-sheet`.
   The graph now shows two routes into `test-email`: they are alternatives.
4. Under **Scenario**, mark `test-password-store` and `test-recovery-sheet` as
   *available at start* and `test-phone` as *lost*, then press **Evaluate**.
5. The result says `test-email` is accessible via `email-recovery`, and lists
   `email-login` as blocked by the missing phone. The graph shows the same with
   icons; the text and the icons never rely on color alone.

**Save encrypted…** asks for a password twice, then where to save. Files saved
by the preview open in the command line, and the other way round. **Export
plain text…** writes the same map as readable JSON, not encrypted.

## Use it from the keyboard

Every action is a button or form field reachable with the Tab key. The graph is a
picture only: the **Resources**, **Routes** and **Scenario** tables hold the
same information as text.

## Tell us what you found

[Open a preview feedback issue](https://github.com/onyks-os/OpSecMap/issues/new?template=preview_feedback.yml).
Describe what you did with fictional resources: never post a real map, a
screenshot of one, or a password. A vulnerability goes through the private
channel in the
[security policy](https://github.com/onyks-os/OpSecMap/blob/main/SECURITY.md)
instead.
