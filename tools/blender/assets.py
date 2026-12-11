"""Finds assets by file name, so they can be moved to other folders."""
import pathlib

ASSETS = pathlib.Path(__file__).resolve().parents[2] / "assets"


def asset(name):
    """Where the file is now; a new one goes into assets/ itself."""
    for path in sorted(ASSETS.rglob(name)):
        if "texture_test" not in path.parts:
            return path
    return ASSETS / name
