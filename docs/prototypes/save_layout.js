// Where each PES version keeps its save, as `pes_savefile::save_layout` spells it: the game's
// folder under Documents\KONAMI, whether an account's folder (a Konami ID, or a Steam ID64 for
// a copy bought on Steam) sits between that folder and `save`, and the save's file name.
// The drafts read this one table so none spells a path by hand; `just draft-save-layout` fails
// when it differs from that function's `match`.
const SAVE_LAYOUT = {
  "2015": ["Pro Evolution Soccer 2015", false, "EDIT.bin"],
  "2016": ["Pro Evolution Soccer 2016", false, "EDIT00000000"],
  "2017": ["Pro Evolution Soccer 2017", false, "EDIT00000000"],
  "2018": ["PRO EVOLUTION SOCCER 2018", false, "EDIT00000000"],
  "2019": ["PRO EVOLUTION SOCCER 2019", true, "EDIT00000000"],
  "2020": ["eFootball PES 2020", true, "EDIT00000000"],
  "2021": ["eFootball PES 2021 SEASON UPDATE", true, "EDIT00000000"],
};

// The save's path for `version` under `konami`, a Documents\KONAMI folder; `account` is the
// account folder's name, read only for a version that has one.
function savePath(konami, version, account) {
  const [folder, accounts, file] = SAVE_LAYOUT[version];
  return `${konami}\\${folder}\\${accounts ? account + "\\" : ""}save\\${file}`;
}
