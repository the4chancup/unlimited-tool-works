# Unlimited Tool Works: Savefile spec: Verification

Part of the [Savefile spec](README.md).

## Verification

- **Container roundtrips**: decrypt → re-encrypt → decrypt again must reproduce
  the payload byte-for-byte for every version (encryption uses a random salt, so
  ciphertexts differ; plaintexts must not). Known-answer tests for the MT19937
  keystream against the Python reference.
- **Codec roundtrips**: read → write → byte-compare for every player and team
  block in real saves of all seven versions (`Midcupping/EDIT.bin` and friends
  are test fixtures; the user's KONAMI `eFootball PES 2021 SEASON UPDATE` save
  is the 20/21 fixture). Sanity anchors already verified on that save: player count
  u16 at 0x60, and every record's appearance playerID at +240 equals its player
  ID at +0.
- **Name fields**: names read as null-terminated UTF-8 (the `♂` in a real PES 19
  name is the bytes `E2 99 82`, colour codes are the ASCII bytes `11 63` + hex)
  from real PES 19 (`PRO EVOLUTION SOCCER 2019` KONAMI save) and PES 21 cup
  saves through the AET compiler Red's `savefile.py` reader, which shares this
  spec's offsets. `display_name()` must strip every colour code in those saves'
  ~30 decorated names and leave every undecorated name unchanged.

  A text that fills its field (no NUL) reads whole and writes back byte-identical, and one byte
  more is refused. A non-UTF-8 name is refused on read (`codec.md` "Text fields hold `len`
  bytes").
- **Export settings versus save interchange**:
  - Generated `settings.toml` carries a boots/gloves ID only when the stored ID is 1 to 100,
    never 0 or a custom ID above 100.
  - An authored ID above 100 is `OutOfRange` naming the key.
  - Full Team TOML still round-trips every stored ID as player-record data.

  Compiler ID assignment remains independent of the authorable settings serializer.
- **Settings completeness**: for every version,
  - each player field in the schema tables is marked `settings`, `compiler_owned` or
    `gameplay` (an `Ownership` match with no wildcard arm);
  - the `settings` set equals `PlayerSettings`' fields;
  - every bit of the appearance block has exactly one carrier (a `PlayerField` row, an
    `INGAME_FACE_FIELDS` row, or an `UNUSED_FACE_BITS` row), with none of it `gameplay`;
  - the two generated templates, `settings.toml`'s and `ingame_face.toml`'s, hold every
    `PlayerSettings` key between them (a commented line for each unset one;
    `boots_id`/`gloves_id` as `""`, which parses back to unset).
- **Cross-implementation parity**: field values must match 4ccEditor's for the same save. The
  evidence is 4ccEditor's own `.4ccs` export of one team per version, taken by the maintainer
  from the save each payload fixture holds (`tests/fixtures/pesNN_parity.4ccs`): read against
  that team, every player equals the codec's read of it, `ingame_face` and the face-type keys
  excepted (the record does not carry them). Aesthetics fingerprints must match
  `compare-saves-*.py` output; the appearance block must be the slice
  `transplant-aesthetics-*.py` rewrites.
- **What the game shows**: the words and numbers we give a save's values are read back from Edit
  mode on PES 2017, 2019 and 2021 (SE-GAME-01 to 03; the rule is in `RUNBOOK.md` "Before a tool
  phase"). Edit mode has no row for the values below, so a read-back would not tell us that one of
  them is wrong:

  | Value | PES versions without a row | What our words rest on |
  |---|---|---|
  | Numbers in attack, numbers in defence | 2017, 2019, 2021 | 4ccEditor alone: 1 few, 2 medium, 3 many. SEN:P-AI calls both unused |
  | Man marking | 2017, 2019, 2021 | The game, in a match: PES 2015's Mark Settings screen, and a team on PES 2021 |
  | Auto change Preset Tactics | 2019, 2021 | PES 2017, which has a row for it. The row Switch Preset Tactics is another setting |
  | Star rating | 2019, 2021 | Nothing: written as stored |
  | Playing attitude | 2021 | Nothing: written as stored |
  | Stronger hand | 2021 | 4ccEditor alone: 0 right, 1 left |
  | Dribbling motion | 2021 | The motions beside it, which count from 1 |
  | Boots and gloves IDs | 2017, 2019, 2021 | The boots and gloves that the player wears in the game |
  | Short name | 2017, 2019, 2021 | Its place in the record |

  Some rows are greyed out and empty unless another setting allows them, such as a hair's parting,
  so a read-back can miss those too. Their bits were measured one by one in the game (`model.md`).
- **Cross-version conversion**: compare against the converters' verified behavior on real team
  data, excluding their documented stale PES20/21 offsets. Assert corrected name and appearance
  fields independently against the target schema; reproducing the known converter corruption is
  not parity.
- **Interchange formats**:
  - Team TOML `from_team` → `to_toml` → `parse` → `apply` onto a copy of the same team
    reproduces the team and its players field for field on every fixture save, and `to_toml` of
    the parsed document is the emitted text again.
  - A partial file touches only the fields it carries (a one-key file leaves everything else
    byte-identical after `write_player`).
  - `.4ccs` decodes the real PES 19 fixture file's 23 players, every mapped field, against the
    ctypes offsets held as literals in the golden test (the fields PES 19's schema lacks are a
    literal list and must be absent).
  - A `.4ccs` read against a team whose roster order differs from its record order puts each
    record on its own player's slot.
  - The `.4cct` fixture's tactics equal the schema codec's for the same team, but for the captain,
    Switch Preset Tactics, Auto Lineup Select and man marking, which the format does not hold, and
    the bench's last nine places, which a Team TOML leaves out.
  - Texport `from_bytes` → `to_bytes` is byte-identical on the real 16, 17, 18, 19, 20 and 21
    fixtures, and the whole tactics and every player record equal what the schema codec reads
    at the golden's literal offsets.
  - `apply` refuses, before any write, a value wider than the target version's field, a text
    the target's field cannot encode or hold, and a NUL. What an import brings down or crops
    instead, with a note, is written as it then stands.
  - The 18/19/20/21 key indices and layouts are measured on real files, and so are the 15/16/17
    payload offsets.
- **Patch equivalence**: compiling a fixture export against a save, and compiling it without a
  save then applying the produced patch to a copy of that save, yield byte-identical savefiles.
  This holds by construction: the compiler has no second savefile write path, so the local
  apply and a later `apply-patch` of the written file are the same `AestheticsPatch::apply`
  over the same patch (`team_compiler/src/output/savefile.rs`).
