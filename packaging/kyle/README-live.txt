ConstructCraft kyle-build (upstream release + Kyle's feature branches, incl. the live link)

1. Close the installed ConstructCraft.
2. Unzip this build to C:\Users\kyles\apps\ConstructCraft-live and run constructcraft.exe.
   On startup it writes %APPDATA%\ConstructCAD\live.json (port + token) and listens on
   127.0.0.1 only.
3. Claude desktop config, constructcraft entry:
     "constructcraft": {
       "command": "C:\Users\kyles\apps\ConstructCraft-live\ccad.exe",
       "args": ["--live", "--lang", "en", "mcp"]
     }
   then restart the Claude app. Every tool call now runs in the open window.

Each command = one undo step (Ctrl+Z). File commands (open/save/export) are refused
over the link; save from the app. Set CONSTRUCTCRAFT_LIVE=0 to turn the link off.
Windows may show a SmartScreen warning since this build is unsigned: More info -> Run anyway.
