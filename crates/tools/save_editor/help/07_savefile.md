**The roster sheet**

**Output rosters to TSV…** writes the sheet members paste into a spreadsheet to
check a cup's teams.

**Fix database**

**Fix database…** repairs the cup's teams and their players, and leaves the game's own
teams as they are:

- on PES 2015 to 2018, it repairs base copies, clearing a stray copy id and a copy
  flag that points at nothing (later games' records have no base-copy flag, so
  their copy ids are kept);
- it clears the face, hair, physique and strip edit flags on every cup player;
- on PES 2017, it also clears every team's strip flag and resets the kit slots to
  their defaults.
