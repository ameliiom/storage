r"""Writes data/storage/tags/item/recipe_tooltip.json: every item a vanilla crafting recipe makes,
read from the game's own recipe files, so Recipe In The Tooltip is attached to exactly those items.

Run after a game update: python -I tools/recipe_tag.py <the version's resources folder>
(%APPDATA%\horizon-launcher\versions\<version>\.local\horizon-client\<game>).
"""
import json
import pathlib
import sys

CRAFTING = {"minecraft:crafting_shaped", "minecraft:crafting_shapeless", "minecraft:crafting_transmute"}


def results(recipes: pathlib.Path) -> list[str]:
    ids = set()
    for f in recipes.glob("*.json"):
        data = json.loads(f.read_text(encoding="utf-8"))
        if data.get("type") in CRAFTING and isinstance(data.get("result"), dict) and "id" in data["result"]:
            ids.add(data["result"]["id"])
    return sorted(ids)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    ids = results(pathlib.Path(sys.argv[1]) / "data/minecraft/recipe")
    if not ids:
        sys.exit("no crafting recipes found there")
    out = pathlib.Path(__file__).resolve().parent.parent / "data/storage/tags/item/recipe_tooltip.json"
    out.write_text(json.dumps({"values": ids}, indent=1) + "\n", encoding="utf-8")
    print(f"{len(ids)} items -> {out}")


if __name__ == "__main__":
    main()
