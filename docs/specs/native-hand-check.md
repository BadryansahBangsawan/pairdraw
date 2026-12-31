# Hand check of the native app

About 30 minutes on a Mac, with "Pairdraw Native.app", then a short part for Windows and Linux. Give the owner this
list in Indonesian. Work on copies of `.fig` files. Report the number that fails and what happened.

## Get the app (macOS, Apple silicon)

The app is the artifact `pairdraw-native-macos` of the latest run of "Native app on macOS" on `native/linux-windows`
(GitHub, Actions; it needs a login and stays 30 days). Unpack it and move "Pairdraw Native.app" to Applications. It is
not notarized: open it once, then choose **Open Anyway** in System Settings, Privacy & Security.

Its data is apart from the installed Pairdraw's, but both use port 7600 and the name `pairdraw` in the settings of
agents: quit the installed one first.

## The interface

1. Home: open a file, search a name with a typing error, scroll sideways, pin a file.
2. Draw a rectangle: the right panel fills, the small bar appears beside it and covers nothing.
3. Drag width and height from the middle of their fields. Click the number, type, Enter.
4. Fold both panels, make the window small and large again. Nothing is cut off.
5. Double-click the top of the window to zoom it; move the window by its top.
6. The red, yellow and green buttons sit well in the island of tabs, also with rulers on.
7. Settings: light, dark, accent colour and language change at once.

## Agents

8. If Claude Code already has a `pairdraw` entry, remove it with `claude mcp remove pairdraw`. In Settings, AI
   assistants, turn on Claude Code, then start Claude Code again and ask it which document is open. No key is typed,
   and it still works after the app is closed and opened again. Its real logo and brand colour show. After the check,
   turn the switch off, and on again in the installed Pairdraw.
9. Let it draw a small screen. Its pointer can be seen, followed and paused.
10. Undo one of its steps from its panel. Your own changes stay.
11. Play its work back, go "back to here", then Command+Z.
12. It asks something on the canvas; answer there.
13. "Note for agent" on a layer, then ask the agent to read its notes: it does the work, answers in the note and marks it
    done.

## Shortcuts

14. Click a number field, then Delete, Command+C, Command+V, Command+Z: only the text of the field changes.
15. Close Settings with Esc, then press R and V: the tool changes without a click.
16. Command+K finds commands, layers and notes. The question mark opens the list of shortcuts.
17. K, then drag the corner of a frame with text: text and lines grow along.
18. Shift+A twice on a frame. Hold Space and drag. I, then click a colour.
19. Settings, Shortcuts: change one, then press the new one.

## Keys repaired on 2026-12-29

20. Command+K: the Down and Up arrows move the mark and Enter runs the marked command. In a list that a command opened,
    Backspace on the empty line goes back.
21. Assets, Manage libraries, Publish library: Enter in the name, the ID or the description publishes.
22. With an image key in Settings, Images: "Generate image…" from Command+K. The caret is already in the prompt, no
    first letter is lost, and Command+Enter sends it.
23. In the picker of variables or of styles, go with Tab or Shift+Tab to Close and press Enter: the picker closes and nothing is
    picked.

## Files and windows

24. Command+O and Command+S with the dialogs of macOS; also one second after an agent did something, while its label still
    moves.
25. Drag a picture from Finder to the canvas.
26. Draw in a new design, never saved, then Quit from the Dock: the app does not ask, it keeps a draft. Open it again:
    Home stands on Drafts and the design has its picture. A saved file with changes, with autosave off: Quit asks first.
27. Copy layers and paste them into Figma.
28. Settings, Images: macOS asks for no password.
29. Open Home with many files and quit at once: no "quit unexpectedly" report.
30. "Check for Updates…" in the application menu, below About: this build answers that updates are not set up.

## The update from 0.22.5

A released 1.0.0 brings the data of 0.22.5 over by itself on its first start. This build does so only when it is told
where the data is. It only reads it.

31. In the installed Pairdraw 0.22.5, note the theme, the language and two recent files, and draw something in a new
    design without saving it. Quit it. Quit "Pairdraw Native" too, then start it from the Terminal:

    ```bash
    PAIRDRAW_TAKEOVER_FROM="$HOME/Library/WebKit/engineer.badry.pairdraw" \
      "/Applications/Pairdraw Native.app/Contents/MacOS/pairdraw-desktop"
    ```

    A card says what came along. The recent files and the unsaved design are there, and theme and language too, unless
    you had already changed them in "Pairdraw Native". If it also offers to bring work from the beta, choose "Not now".
32. Open the installed Pairdraw again: everything is still there.

The update itself, with its download and restart, can only be tried at a release.

## Windows and Linux

These need a computer with a graphics card. The downloads are the artifacts `pairdraw-native-windows` (a `.zip`) and
`pairdraw-native-linux` (a `.deb`, Ubuntu 24.04 or newer) of the latest run of "Native app on Windows".

Like the Mac build, these two keep their data apart from the installed Pairdraw's, from the build after 2026-12-29 07:00 UTC
on. Older downloads share it: do not open those beside 0.22.5.

On Windows, unpack and start "Pairdraw Native.exe"; SmartScreen warns, choose **More info**, then **Run anyway**. On
Linux, install the `.deb` and start it from the app menu.

33. Draw, pan and zoom a large file: smooth, and sharp with the screen scaled to 125 % or 150 %.
34. Type with an input method (Japanese, Chinese or accents); on Windows also AltGr, if the keyboard has it.
35. Open and save with the system's dialogs, drag a file from the file manager onto the window, "Show in folder", move a
    file to the Recycle Bin or the trash.
36. Mouse wheel and touchpad: scroll, zoom and pinch.
37. The built-in browser opens a page, and a real image key saves in Settings.
38. Ctrl+Alt+V pastes properties. Distributing vertically has no key here; its menu entry works.
39. On Linux, also under Wayland.
