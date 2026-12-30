**Hide and Show default body**

The Player menu's FPC entry, **Hide default body (Enable FPC)** or **Show default
body (Disable FPC)** (Ctrl+I), follows the Appearance screen's reading. For players
hidden by their model's own boots ID that is "The default body is currently shown",
so for them the entry hides the body again. **Show default body** on the Appearance
screen does not show their default body either: it keeps a model's own boots ID.

**Copy/swap stats**

Height, weight, every ability, form, injury, weak foot, positions, playing style,
skills and COM styles, stronger foot (and hand, from PES 2020), and the gameplay edit flags move
with the stats. Names, nationality, age, every motion, the star rating and playing
attitude, and every appearance field stay as they are.

While the window is open, a plain click on a player row in the list sets the Destination
to that player, so you can copy one player's stats onto several others with a
click on each and **Copy**.

**Generating a player folder**

**Generate settings.toml…** and **Generate in-game face…** write the selected
player's look to a player folder of your choice, for a team moving its looks from
the save into its export. `ingame_face.toml` holds his in-game face (iris color,
face and hair) and `settings.toml` holds the rest. The save cannot say which players
wear the in-game face, so generate `ingame_face.toml` only for those who do.

When the folder already holds a `settings.toml`, its comments stay while the
values become the player's. `ingame_face.toml` is written whole.
