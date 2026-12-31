# Self test

One add-on that tries the library out inside Archicad. In the demo version, which cannot save,
export or publish, those checks are left out: skip step 8.

1. `cargo archicad` in this folder and in `../selftest-live`, then load both add-ons in the Add-On
   Manager. The event checks need the second one to make changes, as Archicad does not report an
   add-on's own.
2. Restart Archicad, so that it is loaded at start, and open an **empty scratch project**.
3. **Run all automatic tests**. The log is `archicad-rs-selftest.log` in the temporary folder.
4. **Show what events and handlers fired**: checks the events of that run that had not arrived by
   its end, if any. The next run checks them too.
5. On the floor plan, run the interactive items and follow their messages: Dialogs, Message
   boxes, Input with previews, Palettes, Pet palette, Own window.
6. In the 3D window: Hovering in 3D.
7. Prepare integration checks, do the steps it lists, then show what fired again. Checks of steps
   you skip are reported as failures. Opening the file comes last, as it replaces the project.
8. Add an item with the format "Selftest count" to a publisher set and publish it: the report
   window says that the format wrote its file.
9. With an element that has custom properties selected: Hide or show properties, twice.

## Requests by file

The add-on watches a folder for requests, so that a script can run the tests and look at what
they built, without clicking and without message boxes.

`cargo archicad` in `../selftest-live` too, and add that add-on, **Rust Self Test Live**, in the
Add-On Manager. It holds the model and data tests in a form that can be rebuilt while Archicad
runs. Both have to be there when Archicad starts.

A request is a file `requests/<name>.req` in the folder `archicad-rs-selftest` of Archicad's
temporary folder, with one command per line:

| Command | Does |
|---|---|
| `list` | writes the names of the tests to `tests.txt` |
| `run` | runs all tests |
| `run <text>` | runs the tests whose name contains the text, ignoring case |
| `capture <text>` | a plan image of what each such test built when it last ran, and one 3D image of the whole model |
| `capture plan <text>`, `capture 3d <text>` | only one of the two |
| `capture` | images of everything |
| `reload` | handles the whole request in the live add-on, with its latest build |

The results are in `results/<name>/`: `log.txt` (`PASS`, `FAIL`, `LOOK`, `IMAGE` and `ERROR`
lines), the PNG files, and `done`, written last, whose first line is `ok` or `failed`. Use a new
name each time, as `done` of an earlier request stays until the new one is picked up.

From a Linux host with Archicad under Wine (on Windows, the folder is in `%TEMP%`):

```sh
# AppData/Local/Temp of the Wine prefix
D="$WINEPREFIX/drive_c/users/steamuser/AppData/Local/Temp/archicad-rs-selftest"

request() { # name, commands
    printf '%s\n' "${@:2}" > "$D/requests/$1.tmp" && mv "$D/requests/$1.tmp" "$D/requests/$1.req"
    timeout 600 sh -c 'until [ -f "$1" ]; do sleep 1; done' sh "$D/results/$1/done"
    cat "$D/results/$1/done" "$D/results/$1/log.txt"
}

request list-1 list
request stairs-1 'run stair' 'capture stair'
# After changing tests or the library:
(cd ../selftest-live && cargo build-extension-win) && request all-1 reload run
```

Every run builds 240 m further along X, so reruns do not collide.

What reloading cannot do:

- Events, integration handlers, palettes, input and publishing need an add-on that stays in
  memory, so their tests are only in the full add-on, with the code Archicad started with.
  A request without `reload` runs there.
- Menus and other resources are read when Archicad starts: restart after changing them.
- Do not rebuild the full add-on while Archicad runs, as it is loaded from that file.

If nothing happens, `watcher.log` in the folder says why. The add-on reaches Archicad's JSON
interface on port 19723; write another number to the file `port` for another instance. **Run
pending test requests** in the menu handles them by hand. A leftover `requests/<name>.running`
is a request during which Archicad stopped.
