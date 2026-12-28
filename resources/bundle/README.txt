Unlimited Tool Works 0.0.3-dev
==============================

The tools for making and running 4cc's PES cups, in one program:

- The Save editor edits the teams in a savefile and checks them against a cup's rules.
- The Ruleset editor, still being built, makes and edits a cup's rules file.
- The Compiler turns your team's export (its faces, kits, boots and so on) into a CPK and
  installs it in the game.
- The Export upgrader turns an export made in the old format into the one the Compiler reads.

In this version the Compiler and the Export upgrader have no window, so they are greyed out on
the sidebar. You run them through two files in this folder, quick_compile.bat and
quick_upgrade.bat.

This is an early version. If anything goes wrong or reads strangely, please let me know.


Getting started
---------------

1. Unpack this archive into a folder of its own, anywhere you like.
2. Open UTW.exe (utw on Linux). The first time, it asks which PES you play and where to keep
   its settings. Do this before you run quick_compile.bat, which would otherwise compile for
   PES 2019 whichever PES you play.
3. If your PES is not in its usual folder, click the gear at the bottom of the sidebar and set
   "PES folder" to the folder that holds the PES exe. If you change PES later, pick the new one
   in "PES version" there.
4. If you organize a cup, read "For a cup's organizer", further down, before you run either
   .bat file.

The ? button above the gear opens the help, which has a chapter on each tool.


Typing a command
----------------

A few steps below ask you to type a command. To do it, open the folder that holds UTW.exe,
click the address bar at the top of the window, type cmd and press Enter. Type the command in
the black window that opens, then press Enter.

On Linux there are no .bat files, so run these from a terminal in this folder instead. For
quick_compile.bat:

    ./utw --log-file compile_log.txt compiler compile exports

For quick_upgrade.bat, with the path of your savefile in place of <savefile>:

    ./utw --log-file upgrade_log.txt export-upgrader upgrade --all old_exports --savefile <savefile> -o exports

Each run adds to the log file, so delete it first when you want the log of one run.


Upgrading old exports
---------------------

An export in the old format has to be upgraded once before it compiles.

1. Put the old exports in the old_exports folder, each as a folder, a .zip or a .7z.
2. Drag the savefile the teams were made in onto quick_upgrade.bat. It is the file named
   EDIT00000000 (EDIT.bin on PES 2015), in the game's save folder under Documents\KONAMI.
3. Read what the black window says, then press a key to close it. It lists each export's
   warnings and errors, and ends with how many were upgraded. The full report is in
   upgrade_log.txt, beside UTW.exe, until the next run replaces it.
4. The new exports are in the exports folder. Move the old ones you upgraded out of
   old_exports, or the next run lists them as not upgraded because their new folder
   already exists.

A referee export, whose name starts with refs, needs a command of its own, because it takes no
savefile. With the export's name in place of refs Spring:

    UTW.exe export-upgrader upgrade "old_exports\refs Spring" -o exports


Compiling
---------

1. Put the exports in the exports folder. The upgraded ones are already there.
2. Close PES, then double-click quick_compile.bat. It compiles every export in the folder and
   installs the result in the game. It also writes the players' looks into the game's save, and
   keeps the old file beside it with .bak added to its name.
3. Read what the black window says, then press a key to close it. It lists warnings and errors.
   The full report is in compile_log.txt, beside UTW.exe, until the next run replaces it.
4. If a line names dpfilelist_outdated, or anything else that starts with dpfilelist, the game
   needs the official list of the CPKs it loads:

   - close PES and copy the game's download folder (inside the folder that holds the PES exe) to
     a safe place;
   - type this command, which changes nothing yet and lists what it would do:

         UTW.exe compiler upgrade-dpfl

   - if that looks right, type it again with --yes at the end:

         UTW.exe compiler upgrade-dpfl --yes

   - double-click quick_compile.bat again.

   You do this once for each PES.


For a cup's organizer
---------------------

The Compiler's settings are not in the settings window in this version. Change them in the file
settings.toml, with UTW.exe closed. It is in the data folder beside UTW.exe, or in
%APPDATA%\unlimited-tool-works (~/.config/unlimited-tool-works on Linux) if you chose "In my
user folder" when UTW.exe first opened.

1. Before the first compile:

   - copy the game's download folder, inside the folder that holds the PES exe, to a safe
     place. To take every compile out of the game, delete the download folder and put the copy
     back. The players' looks stay in the save;
   - install the official list of CPKs, with the two commands in step 4 of "Compiling";
   - in settings.toml, change multicpk_mode = false to multicpk_mode = true. The teams then go
     into 4cc_41_teams.cpk and the CPKs after it, and the files they share into
     4cc_08_bins.cpk. Without this change, everything goes into 4cc_99_test.cpk, which the game
     loads last, so it would cover every CPK you compile later.

2. Work in this order:

   - import the managers' .ted files into the cup's save, in the Save editor or in the game's
     Edit mode. The game's import doesn't keep the team names, so type them again there, because
     the upgrade finds each team by its name. Then save, and close UTW.exe;
   - drag that save onto quick_upgrade.bat to upgrade the old exports;
   - in settings.toml, change savefile_path = "auto" to that save's path, between single quotes:

         savefile_path = 'D:\My cup\EDIT00000000'

   - double-click quick_compile.bat. It writes the players' looks into that save.

   If the report says team_name_unknown, the Compiler's list of teams lacks that team. This
   command lists the teams it would add from your save, and adds them when you type it again
   with --yes at the end:

       UTW.exe save-editor export-teams-list "D:\My cup\EDIT00000000"

   A .ted imported after the compile replaces the looks of that team's players, so compile
   again after it.

3. For a later matchday:

   - leave only that matchday's exports in the exports folder;
   - before you upgrade an old export, put midcup in its name ("co midcup day 5"), which makes
     it a Midcup export. A Midcup export adds to the team, while a Full one replaces the team's
     kits;
   - in settings.toml, change multicpk_mode back to false, and cpk_name to that matchday's CPK,
     from "4cc_61_midcup" to "4cc_75_midcup".

   Send out the save again with the new CPK, because the players' looks are in the save.

4. Before the save goes out, open it in the Save editor, pick the cup's rules in the list left of
   Live AATF, and check every team with Multi-team AATF, in the Savefile menu. It starts on the
   save's first team alone, so pick the cup's first team in its first Teams box and the last one
   in the second.


If something goes wrong
-----------------------

Every message has a code, such as fpc_undershorts_break_hiding. The help explains each one, at
the end of its tool's chapter.

To report a problem with the Save editor, click the "Report a problem" button at the bottom of
the sidebar, and post the file it saves on the /aesco/ server or the divegrass thread. For
quick_compile.bat or quick_upgrade.bat, post compile_log.txt or upgrade_log.txt instead. If
there is no such file, post what the black window says.
