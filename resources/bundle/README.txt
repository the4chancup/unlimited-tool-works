Unlimited Tool Works 0.1.0-dev
==============================

The tools for making and running 4cc's PES cups, in one program:

- The Compiler turns your team's export (its faces, kits, boots and so on) into a CPK and
  installs it in the game.
- The Save editor edits the teams in a savefile and checks them against a cup's rules.
- The Export upgrader turns an export made in the old format into the one the Compiler reads.
- The Ruleset editor, still being built, makes and edits a cup's rules file.

This is an early version. If anything goes wrong or reads strangely, please let me know.


Getting started
---------------

1. Unpack this archive into a folder of its own, anywhere you like.
2. Open UTW.exe (utw on Linux). The first time, it asks which PES you play and where to keep
   its settings.
3. If your PES is not in its usual folder, click the gear at the bottom of the sidebar and set
   "PES folder" to the folder that holds the PES exe.

The ? button above the gear opens the help, which has a chapter on each tool.


Compiling an export
-------------------

1. Put the export in the exports folder, beside UTW.exe. If it is in the old format, upgrade it
   first (below).
2. Open the Compiler. Red cells have errors, and pointing at one shows what they are.
3. If there is an "Upgrade DpFileList" button beside Compile, copy the game's download folder
   (inside the folder that holds the PES exe) to a safe place, then click the button. It installs
   the official list of the CPKs the game loads, and renames the CPKs in that folder to match.
4. Close PES and click Compile.

After that, double-clicking quick_compile.bat opens the program and compiles right away. On
Linux, run this from a terminal in this folder instead:

    ./utw --gui compiler compile

A compile also writes the players' looks into your savefile.


Upgrading an old export
-----------------------

1. Put it in the old_exports folder, as a folder, a .zip or a .7z.
2. Open the Export upgrader, and in "Save" pick the savefile the team was made in.
3. Click Upgrade. The new export goes into the exports folder.


For a cup's organizer
---------------------

1. Before the first compile:

   - copy the game's download folder, inside the folder that holds the PES exe, to a safe
     place. To take every compile out of the game, delete the download folder and put the copy
     back. The players' looks stay in the save;
   - click "Upgrade DpFileList" in the Compiler, if the button is there;
   - in the settings, under The Compiler, tick "Cup DLC mode". The teams then go into
     4cc_41_teams.cpk and the CPKs after it, and the files they share into 4cc_08_bins.cpk.
     Without it, everything goes into 4cc_99_test.cpk, which the game loads last, so it would
     cover every CPK you compile later.

2. Work in this order:

   - import the managers' .ted files into the cup's save, in the Save editor or in the game's
     Edit mode, which leaves the team names for you to rewrite;
   - upgrade the old exports with that save picked in "Save";
   - in the settings, set "Savefile" to that save, then compile. The compile writes the
     players' looks into it, and keeps the old file beside it as .bak.

   A .ted imported after the compile replaces the looks of that team's players, so compile
   again after it.

3. For a later matchday:

   - leave only that matchday's exports in the exports folder;
   - upgrade them as Midcup, in the Export upgrader's "Export type" column. A Midcup export
     adds to the team, while a Full one replaces the team's kits;
   - untick "Cup DLC mode" and set "Output CPK name" to that matchday's, from 4cc_61_midcup to
     4cc_75_midcup.

   Send out the save again with the new CPK, because the players' looks are in the save.

4. Before the save goes out, open it in the Save editor, pick the cup's rules in the list left of
   Live AATF, and check every team with Multi-team AATF, in the Savefile menu.


If something goes wrong
-----------------------

Every message has a code, such as fpc_undershorts_break_hiding. The help explains each one, at
the end of its tool's chapter.

To report a problem, click the "Report a problem" button at the bottom of the sidebar, and post
the file it saves on the /aesco/ server or the divegrass thread.
