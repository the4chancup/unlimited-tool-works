# merged_models fixtures

Real member-export files for the PES 18-21 `.model` parts merge: the face folder `Faces/XXX03 - Gym Rat` of the
4CCTANGIBLES Aesthetics Export (2026 winter cup), whose `parts_rat.model` and `uniform_rat.model` both become
`fcl_hair`. Converted one by one, the two parts' shared bones disagreed at `dsk_hip` only by
float noise; `sk_chest` was a root in one part and parented in the other. Both are inside the
FMDL merge's tolerance and root rule, so the face compiles on PES 21. The folder's
`boots.model` is not copied: it is the boots package's part, not the face's.

| File | Size | What it is |
|---|---|---|
| `parts_rat.model` | 780,688 | the first `fcl_hair` part |
| `uniform_rat.model` | 383,792 | the second `fcl_hair` part |
| `materials.mtl` | 5,320 | the folder's material set, which both parts use |
| `rat.dds` | 349,680 | the `rat` and `dumbbell` materials' texture |
| `boot_c.dds`, `boot_n.dds`, `boot_sr.dds` | 87,536 / 87,536 / 22,000 | the `Boots_Game*` materials' textures, which the two parts do not use |

The `.mtl`'s `uni_*` materials name the game's own `model/character/uniform/common/*.dds` paths, which need
no export file.
