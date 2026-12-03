# apk fixtures

Game-derived data, Konami's, kept for interoperability (see the repository README). The two
packs are one per container layout; the PNGs are regions of their textures, decoded by a separate
script (not by this crate) to check the crate's decoder against.

| File | Source | Notes |
|---|---|---|
| `pes21_gamePlan.bin` | PES 2021 `Data/dt11_x64.cpk`, entry `common/menu/general/gamePlan.bin` | 469,497 bytes, WESYS-wrapped; pack name before the chunk area (at 0x30); two textures, `tex000` 1024x880 BC3 and `tex001` 255x126 ARGB8888; 60 regions |
| `pes14_pitchFigureGamePlan.bin` | PES 2014 `Data/dt11.cpk`, entry `pes14_win_dat/common/menu/parts/pitchFigureGamePlan.bin` | 57,364 bytes, WESYS-wrapped; pack name after the chunk area (at 0x14); one texture, `tex000` 512x512 BC3; one region |
| `pes21_gmPlanGameField.png` | the region `gmPlanGameField` of `pes21_gamePlan.bin`'s `tex000`, pixels (480, 0) to (960, 573) | 480x573 RGBA |
| `pes21_gmPlanMarkCircle.png` | the region `gmPlanMarkCircle` of `pes21_gamePlan.bin`'s `tex000`, pixels (960, 284) to (981, 305) | 21x21 RGBA, transparent pixels |
| `pes14_pitchTexBaseGamePlan.png` | the region `pitchTexBaseGamePlan` of `pes14_pitchFigureGamePlan.bin`'s `tex000`, pixels (0, 0) to (326, 418) | 326x418 RGBA |
