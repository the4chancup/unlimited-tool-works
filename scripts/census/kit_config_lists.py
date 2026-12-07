"""The kit configs' census input lists: the three Everything searches the
`kit-config-census` recipe runs, each through `list_files.py`, writing
`loose.txt`, `referee.txt` and `containers.txt` into the folder given.

Run: python scripts/census/kit_config_lists.py <folder>
(needs Everything's HTTP server on 127.0.0.1:80)
"""

import subprocess
import sys
from pathlib import Path

# (Everything search, list file name), in run order. The searches are the
# recipe's own: substring matches, not glob patterns.
SEARCHES = [
    ("_realUni.bin", "loose.txt"),
    ("path:uniform\\team\\referee\\referee_ .bin", "referee.txt"),
    ("UniformParameter .bin", "containers.txt"),
]

LIST_FILES = Path(__file__).resolve().with_name("list_files.py")


def run_search(search, out):
    """One Everything search through `list_files.py`."""
    subprocess.run(
        [sys.executable, str(LIST_FILES), search, out],
        check=True,
    )


def main(folder, run=run_search):
    """Writes the three list files into `folder` through `run(search, out)`."""
    for search, name in SEARCHES:
        run(search, str(Path(folder) / name))


if __name__ == "__main__":
    main(sys.argv[1])
