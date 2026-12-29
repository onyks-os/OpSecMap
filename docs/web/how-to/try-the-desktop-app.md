# Try the desktop app

The desktop app is the window meant for real maps once the encryption has been
reviewed: it draws the map as a graph, lets you edit it with forms, evaluates
scenarios as you change them, and opens and saves the same files as the command
line. It has no web view, so it can clear passwords and decrypted maps from
memory.

!!! warning "Fictional maps only, for now"
    The app is in development and the encryption has not been independently
    reviewed. Use invented names such as `test-email` and `test-phone`.

## Install it on Linux

1. Download `opsecmap-app-0.1.0.flatpak` from the
   [latest release](https://github.com/onyks-os/OpSecMap/releases/latest).
2. Optional: [check its signature](https://github.com/onyks-os/OpSecMap/blob/main/docs/verification.md).
3. Install it; Flatpak fetches the Freedesktop runtime from Flathub if it is
   missing:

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

## See an example first

An empty map offers two made-up examples, also under **File** › **Open an
example**. Each takes less than a minute: press the button in the bar at the
top, and watch the graph.

- **You lose your phone**: the authenticator and the email app are on the same
  phone. Knowing the password is not enough any more, and the bank, which
  confirms by email, closes too.
- **Two emails in a circle**: the recovery email can only be recovered through
  the main one.

Both end with the fix. **Hide these steps** leaves the example on screen, to
change it as you like.

## A first map in five minutes

1. Double-click the empty graph area and name a resource `Test email`. Do
   the same for `Test phone`, `Test password manager` and `Test recovery
   sheet`. The app makes an ID from each name, such as `test-email`.
2. Drag from `Test password manager` to `Test email`: this adds a route that
   reaches the email with the password manager. Then drag `Test phone` onto
   that route: the route now needs both.
3. Drag from `Test recovery sheet` to `Test email`. The graph now shows two
   routes into the email: they are alternatives.
4. Click `Test password manager` and `Test recovery sheet` once each, to mark
   them *available at start*, and `Test phone` twice, to mark it *lost*. Each
   click moves a resource to the next role.
5. The **Result** on the left says the email is accessible through the
   recovery sheet, and lists the other route as blocked by the missing phone.
   The graph shows the same: each resource has an icon, and a closed route a
   dashed outline. Hover over it to read what it is missing.
6. **What to do**, above the result, is the short answer: a list of what to add,
   in plain words. Here it asks for another way into the email, because losing
   the recovery sheet closes every way in you wrote down. An item goes away
   when the map has what it asks for. The app says "locked out" only for a
   resource whose **Documentation** you set to *complete*, from its right-click
   menu: that is you saying that there is no other way in.
7. Under **If you lost one more thing**, the result lists what else you would
   lose with each thing you still have. Here everything rests on the recovery
   sheet.

To start faster, pick a template instead: an empty map shows buttons such as
**Email account** and **Bank account**, and the **Add** menu has all of them.
A template adds one account or device with its usual ways in, and what those
need: **Email account** also brings a phone number, a password manager, an
authenticator app and printed backup codes. Templates share what they have
in common, so adding **Bank account** next reuses the same phone number.
They are generic patterns, not facts about any provider: rename, remove and
add until the map matches yours.

Right-click a resource or a route for everything else: rename it, set its role
or documentation, stop needing a prerequisite, or remove it. Drag the
background to move around, and zoom with Ctrl and the scroll wheel, a pinch,
or the buttons above the graph. The forms on the left do the same from the
keyboard: type only a name, and the app makes the ID, showing it in grey
before you add; for a route, choosing what it reaches and what it needs is
enough, and the name is made from them. Type an ID only to choose your own.

Many people under stress write to customer support. To see whether that would
help, right-click an account, then **Customer support** › **Add as a way in**.
The new resource means "support accepts that it is me", and starts with one way
to prove it, an ID document. Change it to what they really ask for: if they
call the number you lost, or write to the account you want back, the map shows
it. Mark it as lost to see what happens if they refuse. If one company runs two
of your accounts, drag from its support to the other account too.

Add it only if you know they do this. Many free services do not, and a way in
that does not exist makes the map look safer than it is. The map also does not
say who else could convince them: it is about what you lose, not about
attackers.

A mistake is never final: **Edit** › **Undo** (Ctrl+Z) takes back the last
change to the map, up to the last 100, and **Redo** (Ctrl+Y or
Ctrl+Shift+Z) does it again. Adding a template is one change, whatever it
added. The roles of the scenario are saved with the map, but undo leaves
them as they are.

The **File** menu has **Save encrypted…**, which asks where to save and then
for a password twice, and **Export as plain JSON…**, which writes the same map
as readable text, not encrypted. Files open in the command line, and the other
way round. **Export picture as SVG…** writes the graph as a picture, to print
or put in a document; SVG opens in any web browser. Like the JSON export, it
is not encrypted, and the app says so before writing it. A saved
file also holds the scenario, so a map opens as you left it. If anything is not
saved, opening another map, starting a new one or closing the window asks first.

### Routes that go in a circle

A recovery email that you can only recover through the main email is no way
back in: the two wait for each other. Nothing shows it while everything works,
so the app looks for these routes in every map. It marks them with ⚠ in the
graph and explains them in the **Result**. To fix one, add an independent way
in, such as a printed backup code. The warning only knows the routes in the
map: it goes away if you add another way into the recovery email.

### Things that go together

A theft rarely takes one thing. Under **Kept together**, at the end of the left
panel, name a bag or a drawer and tick what is in it. **If you lost one more
thing** then says what else goes with all of it, which can be far more than each
thing alone. **Lose it all**, in the **Scenario**, marks all of it as lost.

### Print an emergency sheet

When you lose the phone or the computer, this app may be out of reach too.
Mark in the scenario what you have, then choose **File** › **Export emergency
sheet…**, open the file in a browser and print it. For each thing you have, and
for each group, it lists the steps to get back in, in order, the other ways to
try, and what has no way back in.

The file is not encrypted and names every way into your accounts. Delete it once
it is printed, and keep the paper away from the things it is about: a sheet in
the stolen bag helps the wrong person. Print a new one when the map changes.

## Use it from the keyboard

Every action is a button, menu or form field reachable with the Tab key, and
screen readers such as Orca read them through AccessKit. The graph's nodes are
buttons too: Enter or Space changes a resource's role, F2 renames the node
that has focus, and Delete removes it.

| Keys | Action |
| :--- | :----- |
| Ctrl+N | New map |
| Ctrl+O | Open a map |
| Ctrl+S | Save encrypted |
| Ctrl+Z | Undo |
| Ctrl+Y or Ctrl+Shift+Z | Redo |
| Ctrl+F | Find a resource or route by name or ID |
| Ctrl+B | Reduce the side panel to a strip, or bring it back |
| F | Show the whole map |
| + and − | Zoom in and out |
| 0 | Back to 100 % |
| F2 | Rename the node that has focus |
| Delete | Remove the node that has focus |

The button at the top of the side panel does the same as Ctrl+B, and so does
dragging the panel's edge to the left. While the panel is reduced, the strip
shows ⚠ if a route goes in a circle.

**Edit** › **Find…** (Ctrl+F) opens a search box over the graph. As you type,
the view glides to the first resource or route whose name or ID contains the
text, and highlights it; Enter goes to the next one, Shift+Enter to the one
before, and Escape closes the box.

While you type in a text field, the keys act on the text instead: there
Ctrl+Z undoes typing, and F is a letter. The menus show the same keys next
to their items. The **Scenario**, **Result**, **Resources**, **Routes**
and **Kept together** sections hold the same information as text, and add or remove anything the
graph can.

## Tell us what you found

[Open a feedback issue](https://github.com/onyks-os/OpSecMap/issues/new?template=app_feedback.yml). Describe what you did with fictional
resources: never post a real map, a screenshot of one, or a password. A
vulnerability goes through the private channel in the
[security policy](https://github.com/onyks-os/OpSecMap/blob/main/SECURITY.md)
instead.
