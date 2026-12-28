# Hand check of the native app on macOS

About 20 minutes, with "Pairdraw Native.app". Give the owner this list in Indonesian. Its data is apart from the
installed Pairdraw's, but both use port 7600 and the name `pairdraw` in the settings of agents: quit the installed one
first. Work on copies of `.fig` files. Report the number that fails and what happened.

**The interface**

1. Home: open a file, search a name with a typing error, scroll sideways, pin a file.
2. Draw a rectangle: the right panel fills, the small bar appears beside it and covers nothing.
3. Drag width and height from the middle of their fields. Click the number, type, Enter.
4. Fold both panels, make the window small and large again. Nothing is cut off.
5. Double-click the top of the window to zoom it; move the window by its top.
6. The red, yellow and green buttons sit well in the island of tabs, also with rulers on.
7. Settings: light, dark, accent colour and language change at once.

**Agents**

8. Connect Claude Code, with the app open and once more after each start of the app, which gives it a new key. The
   switch in Settings, AI assistants does not serve this build: it starts `pairdraw-mcp`, which comes from npm today and
   finds only the installed Pairdraw. In the Terminal:

   ```bash
   claude mcp remove pairdraw
   ```

   ```bash
   claude mcp add --transport http pairdraw http://127.0.0.1:7600/mcp --header "Authorization: Bearer $(plutil -extract authToken raw "$HOME/Library/Application Support/engineer.badry.pairdraw.native/mcp.json")"
   ```

   Its real logo and brand colour show.
9. Let it draw a small screen. Its pointer can be seen, followed and paused.
10. Undo one of its steps from its panel. Your own changes stay.
11. Play its work back, go "back to here", then Command+Z.
12. It asks something on the canvas; answer there.
13. "Note for agent" on a layer, then ask the agent to read its notes: it does the work, answers in the note and marks it
    done.

**Shortcuts**

14. Click a number field, then Delete, Command+C, Command+V, Command+Z: only the text of the field changes.
15. Close Settings with Esc, then press R and V: the tool changes without a click.
16. Command+K finds commands, layers and notes. The question mark opens the list of shortcuts.
17. K, then drag the corner of a frame with text: text and lines grow along.
18. Shift+A twice on a frame. Hold Space and drag. I, then click a colour.
19. Settings, Shortcuts: change one, then press the new one.

**Files and windows**

20. Command+O and Command+S with the dialogs of macOS.
21. Drag a picture from Finder to the canvas.
22. Change a document, then Quit from the Dock: the app asks first.
23. Copy layers and paste them into Figma.
24. Settings, Images: macOS asks for no password.
25. Open Home with many files and quit at once: no "quit unexpectedly" report.
26. "Check for Updates…" in the application menu, below About: this build answers that updates are not set up.
