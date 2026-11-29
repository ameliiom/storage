# Storage

For [Horizon](https://playhorizon.dev) (Minecraft: Java Edition 26.3 in Rust). Open any chest that touches other chests, and beside the chest's own screen a panel shows everything in all of them as one list: same items merged with their total, search, sort. No new blocks, no cables: your chests, your inventory and the cursor stay the game's own. English and Arabic.

## How it plays
- **Open any chest, barrel or shulker box** joined to others (touching, or touching one that does). The panel sits beside the chest screen, as tall as it, on the left (away from the game's toasts); with the recipe book open it takes the other side, or steps away when there's no room. Its empty search box says how many chests it holds ("Search 4 chests…"), and the search clears when the screen closes.
- **Recipe in the tooltip**: hold Shift over an item to see its recipe as a small crafting grid; cells you lack (bag and chests around you) show red, as in the recipe book. Not on the crafting table or your inventory, where the recipe book is.
- **Quick-stash**: press **`** (beside 1) near your chests, no screen open: everything in your bag (not the hotbar) that already has a home in the chests around you goes there, with a chest sound and the count.
- **Take and put with the game's own clicks**, as on any slot: click an entry for a stack (right-click: half), **Shift-click** straight into your inventory; with something on the cursor, click the list to put it in (right-click: one). **Q** over an entry drops one, **Ctrl+Q** a stack.
- **Search** in any language, `@mod` for a mod's items, `#tag` for an item tag, `$text` inside tooltips (`$sharp` finds Sharpness swords, in any language); the **x** clears it.
- Items show as they are: enchantment glint, durability bar, the game's own tooltip.
- Worn and enchanted copies of one item are **grouped** under one entry (marked +); click it to see each.
- **Pin** an entry with a middle-click: pinned items stay first, remembered between games.
- The panel uses the **whole screen height** beside the chest.
- **Tabs** on the panel's side: everything, tools and armour, food, redstone, materials, blocks, other mods.
- **Sort** by count, name, mod, id or what changed last (right-click the sort button to reverse). The list holds still while you shift-click.
- Four buttons under the list, one job each: **Tidy** (brush) sorts what the screen shows, every joined chest compacted with like beside like, and your bag (not the hotbar); **Deposit** (hopper) puts in what storage already holds; **Restock** (dropper) fills your stacks from storage; the **order** button sorts the list.
- **Label** a chest by hanging an item frame on it: that item (and things like it) goes there first.
- A **capacity bar** shows how full the chests are; hover it for the numbers.
- Without the panel (your own inventory, a lone chest), a small brush at the top right of your inventory, or on a chest's inventory row, tidies your bag the same way.
- Every move updates every open panel at once, so friends see the same storage.
- **Crafting table, furnace…** touching your chests: the same panel shows beside it, to grab ingredients or fuel.

## Comforts from Skills
With [Skills](https://github.com/ameliiom/skills) 0.2 or later, a sixth tree, **Organization**, grows as you move items and open chests:
- **Where Is It?**: F over an entry shows everyone where it is: with [Team](https://github.com/ameliiom/team) installed, a Team marker (your colour, the chest's icon, its distance, on the map too) over the chest holding the most of it; without Team, its chests glow.
- **Quick Deposit**: Shift-click the Deposit button and your whole inventory (not the hotbar) goes in.
- **Recipes From Chests**: at a crafting table beside your chests, one click on a recipe in the recipe book takes the ingredients from the chests.
- **Bigger Network** I/II/III: 64, 256 and 1024 chests together (16 to start).
- **Running Low**: a pinned item keeps a minimum (Ctrl + wheel over it, a stack at a time); below it the entry turns red, and an item you ran out of still shows, empty and red.
- **Tidy On Close**: when you close a chest after something moved, the chests and your bag tidy themselves (not while a friend has them open), so the Tidy button goes away.
- **Storage In Your Bag**: open your own inventory within reach of your chests (5 blocks) and the same panel shows beside it; walk away and it goes.
- **Shulker Peek**: hover a shulker box anywhere and its 27 slots show in the tooltip, items and counts in the game's own slots.
- **Shulker From Your Bag** (after Peek): right-click a shulker box on your inventory screen and it opens without placing it, in the game's own chest screen; every change stays in the box. The box moves to your hand while it is open (its slot is locked, so it can't go inside itself) and goes back when you close it.
- **Furnaces From Chests**: a furnace, smoker or blast furnace touching your chests takes ore, raw food and fuel from them and puts the results back. Only ores, raw metals and raw food are cooked (item tag `storage:furnace_input`) and only coal, charcoal, coal blocks, blaze rods and dried kelp blocks are burned (`storage:furnace_fuel`); your cobblestone, sand and logs are never touched.

Each comfort can be turned off in the mod's settings. Without Skills, the server setting **All comforts without Skills** opens them all.

## Install
Needs [Kit](https://github.com/ameliiom/kit) 0.1 or later, the shared code of these mods, installed the same way (`kit.hmod`, `mod.kit:true`).

1. Copy `storage.hmod` into `%APPDATA%\horizon\horizon-native-mods\`.
2. Add the line `mod.storage:true` to `%APPDATA%\horizon\horizon-mods.txt`.
3. Build: the launcher's Mods page **Build**, or `horizon-launcher native-build --instance horizon --trust-native-code`. A native mod runs with your rights: install it only from a source you trust.

The server and every player need the mod. Built for Horizon Nightly `f037744` (2026-11-21).

## Add your containers
Any block with slots can join: add it to the block tag `storage:linked` from a data pack.

## Licence
MIT, see [LICENSE](LICENSE). Not affiliated with the Horizon project.
