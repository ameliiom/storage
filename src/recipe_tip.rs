//! Recipe in the tooltip: hover an item a crafting recipe makes and hold Shift: its recipe shows
//! in the tooltip as a 3 x 3 grid of the game's slots, each cell the ingredient's item, a cell red
//! where your bag and the joined chests around you don't hold enough of it (as the recipe book
//! marks what is missing). Not on the crafting table or your inventory, where the recipe book
//! shows it already. An item part on the item tag `storage:recipe_tooltip` (every item a vanilla
//! crafting recipe makes, `tools/recipe_tag.py`); the counts come from the server (`Stock`).
use crate::payloads::{self, Stock, StockAsk};
#[allow(unused_imports)]
use mod_api::prelude::*;
use mod_api::{ClientHost, IPayloadContext, ItemKey, Recipe, TooltipComponentDrawEvent, TooltipComponentEvent, VarLong};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const CELL: f32 = 18.0;
const SPRITE: &str = "container/slot";
/// GLFW's Shift bit in `ClientHost::modifiers`.
const SHIFT: u32 = 1;
/// Milliseconds between two asks for the same item's counts.
const ASK_EVERY: u64 = 1000;

/// Which ingredient each of the 9 cells shows, from a shaped recipe's `pattern` (rows of keys,
/// a space for an empty cell; its non-empty cells take the ingredients in order) or, shapeless,
/// the first cells in order. None when the recipe doesn't fit 3 x 3.
pub fn layout(pattern: Option<&[String]>, ingredients: usize) -> Option<[Option<usize>; 9]> {
    let mut cells = [None; 9];
    let mut next = 0;
    match pattern {
        Some(rows) => {
            if rows.len() > 3 || rows.iter().any(|r| r.chars().count() > 3) {
                return None;
            }
            for (y, row) in rows.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    if c != ' ' {
                        cells[y * 3 + x] = Some(next);
                        next += 1;
                    }
                }
            }
        }
        None => {
            for cell in cells.iter_mut().take(ingredients) {
                *cell = Some(next);
                next += 1;
            }
        }
    }
    (next == ingredients && ingredients > 0 && ingredients <= 9).then_some(cells)
}

/// The cells missing an ingredient: for each item group (cells showing the same ingredient's
/// first item), what the stock holds of its items against the cells that need it.
pub fn missing(groups: &[Option<(String, Vec<String>)>; 9], stock: &HashMap<String, u64>) -> [bool; 9] {
    let mut need: HashMap<&str, u64> = HashMap::new();
    for (first, _) in groups.iter().flatten() {
        *need.entry(first.as_str()).or_default() += 1;
    }
    let mut out = [false; 9];
    for (i, cell) in groups.iter().enumerate() {
        if let Some((first, items)) = cell {
            let have: u64 = items.iter().map(|id| stock.get(id).copied().unwrap_or(0)).sum();
            out[i] = have < need[first.as_str()];
        }
    }
    out
}

/// A recipe's grid for drawing: each cell's group (its first item's id), and the items that fit
/// it with their ids (the one shown is the first the player holds, else the first).
type Grid = [Option<(String, Vec<(ItemKey, String)>)>; 9];

struct State {
    /// The grid of each item asked about (None: no crafting recipe makes it).
    grids: HashMap<ItemKey, Option<Grid>>,
    /// What the bag and the chests around hold, by item id, as the server last said.
    stock: HashMap<String, u64>,
    /// When each item's counts were last asked for (client millis).
    asked: HashMap<ItemKey, u64>,
    /// Ids to ask about on the next client tick (a tooltip hook can't send).
    pending: Vec<String>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| State { grids: HashMap::new(), stock: HashMap::new(), asked: HashMap::new(), pending: Vec::new() }))
}

/// Whether the open screen is one where the recipe book shows recipes (crafting table, inventory).
static BOOK_SCREEN: AtomicBool = AtomicBool::new(false);

pub fn book_screen(on: bool) {
    BOOK_SCREEN.store(on, Ordering::Relaxed);
}

fn grid_for(host: &dyn ClientHost, item: ItemKey) -> Option<Grid> {
    if let Some(g) = with(|s| s.grids.get(&item).cloned()) {
        return g;
    }
    let recipes = host.recipes_of_type("minecraft:crafting");
    let grid = recipes.iter().filter(|r| r.results.first().is_some_and(|s| s.item() == item)).find_map(|r| build(host, r));
    with(|s| s.grids.insert(item, grid.clone()));
    grid
}

fn build(host: &dyn ClientHost, r: &Recipe) -> Option<Grid> {
    let pattern: Option<Vec<String>> = r.json.get("pattern").and_then(|p| p.as_array()).map(|rows| rows.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect());
    let cells = layout(pattern.as_deref(), r.ingredients.len())?;
    let mut grid: Grid = Default::default();
    for (cell, i) in cells.iter().enumerate() {
        let Some(i) = i else { continue };
        let keys = r.ingredients[*i].item_keys(host).ok()?;
        let items: Vec<(ItemKey, String)> = keys.iter().map(|k| (*k, k.id(host))).collect();
        grid[cell] = Some((items.first()?.1.clone(), items));
    }
    Some(grid)
}

fn on(host: &dyn ClientHost) -> bool {
    host.modifiers().bits & SHIFT != 0 && !BOOK_SCREEN.load(Ordering::Relaxed) && crate::setting::RECIPE_TIP.read_client(host)
}

/// Asks the server for the counts of a grid's items, at most once a second per item.
fn ask(host: &dyn ClientHost, item: ItemKey, grid: &Grid) {
    let now = host.millis();
    let due = with(|s| {
        let due = s.asked.get(&item).is_none_or(|t| now.saturating_sub(*t) >= ASK_EVERY);
        if due {
            s.asked.insert(item, now);
        }
        due
    });
    if !due {
        return;
    }
    with(|s| {
        s.pending.extend(grid.iter().flatten().flat_map(|(_, items)| items.iter().map(|(_, id)| id.clone())));
        s.pending.sort();
        s.pending.dedup();
    });
}

/// Client tick: sends what the tooltips asked about.
pub fn flush(host: &mut dyn ClientHost) {
    let ids = with(|s| std::mem::take(&mut s.pending));
    if ids.is_empty() {
        return;
    }
    if let Some(token) = payloads::STOCK_ASK.get()
        && let Err(e) = token.send(host, &StockAsk { ids })
    {
        eprintln!("[storage] asking the stock: {e:?}");
    }
}

/// Client: the server's counts arrived.
pub fn received(stock: Stock, _: &mut dyn IPayloadContext) -> Result<(), String> {
    with(|s| {
        for (id, n) in stock.ids.into_iter().zip(stock.counts) {
            s.stock.insert(id, n.0.max(0) as u64);
        }
    });
    Ok(())
}

/// Server: the counts of `ids` in the player's bag and the joined chests around them.
pub fn answer(ask: StockAsk, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let p = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    let ids: Vec<String> = ask.ids.into_iter().take(64).collect();
    let counts = crate::server::stock(host, p, &ids);
    if let Some(token) = payloads::STOCK.get() {
        let reply = Stock { ids, counts: counts.into_iter().map(|n| VarLong(n.min(i64::MAX as u64) as i64)).collect() };
        token.send(host, p, &reply).map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Tip;

#[mod_api::horizon_part]
impl mod_api::ItemPart for Tip {
    fn tooltip_component(&self, host: &dyn ClientHost, event: &mut TooltipComponentEvent<'_>) -> Option<[f32; 2]> {
        if !on(host) {
            return None;
        }
        let grid = grid_for(host, event.stack.item())?;
        ask(host, event.stack.item(), &grid);
        Some([3.0 * CELL, 3.0 * CELL + 2.0])
    }

    fn tooltip_component_draw(&self, host: &dyn ClientHost, event: &mut TooltipComponentDrawEvent<'_>) {
        if !on(host) {
            return;
        }
        let Some(grid) = grid_for(host, event.stack.item()) else { return };
        let groups: [Option<(String, Vec<String>)>; 9] =
            std::array::from_fn(|i| grid[i].as_ref().map(|(first, items)| (first.clone(), items.iter().map(|(_, id)| id.clone()).collect())));
        let (red, held): ([bool; 9], [Option<ItemKey>; 9]) = with(|s| {
            let held = std::array::from_fn(|i| {
                grid[i].as_ref().map(|(_, items)| items.iter().find(|(_, id)| s.stock.get(id).is_some_and(|n| *n > 0)).unwrap_or(&items[0]).0)
            });
            (missing(&groups, &s.stock), held)
        });
        let [x, y] = event.origin;
        for (i, shown) in held.iter().enumerate() {
            let at = [x + (i % 3) as f32 * CELL, y + (i / 3) as f32 * CELL];
            crate::client::sprite(&mut *event.draw, SPRITE, [at[0], at[1], CELL, CELL]);
            let Some(key) = shown else { continue };
            if red[i] {
                event.draw.fill([at[0] + 1.0, at[1] + 1.0, 16.0, 16.0], 0x80FF_0000);
            }
            event.draw.item(*key, [at[0] + 1.0, at[1] + 1.0], 16.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(r: &[&str]) -> Vec<String> {
        r.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_shaped_recipe_keeps_its_pattern() {
        // A stone pickaxe: three on top, two sticks down the middle.
        let cells = layout(Some(&rows(&["XXX", " # ", " # "])), 5).unwrap();
        assert_eq!(cells, [Some(0), Some(1), Some(2), None, Some(3), None, None, Some(4), None]);
        // A 2 x 2 (crafting table) sits in the top left.
        let cells = layout(Some(&rows(&["##", "##"])), 4).unwrap();
        assert_eq!(cells, [Some(0), Some(1), None, Some(2), Some(3), None, None, None, None]);
        // The pattern and the ingredients must agree, and fit 3 x 3.
        assert!(layout(Some(&rows(&["##"])), 3).is_none());
        assert!(layout(Some(&rows(&["####"])), 4).is_none());
    }

    #[test]
    fn a_shapeless_recipe_fills_in_order() {
        assert_eq!(layout(None, 2).unwrap(), [Some(0), Some(1), None, None, None, None, None, None, None]);
        assert!(layout(None, 0).is_none() && layout(None, 10).is_none());
    }

    #[test]
    fn a_cell_is_red_when_the_bag_and_chests_lack_it() {
        let cell = |first: &str, ids: &[&str]| Some((first.to_string(), ids.iter().map(|s| s.to_string()).collect::<Vec<_>>()));
        // Three planks (any wood) and two sticks.
        let mut groups: [Option<(String, Vec<String>)>; 9] = Default::default();
        groups[0] = cell("oak_planks", &["oak_planks", "birch_planks"]);
        groups[1] = cell("oak_planks", &["oak_planks", "birch_planks"]);
        groups[2] = cell("oak_planks", &["oak_planks", "birch_planks"]);
        groups[4] = cell("stick", &["stick"]);
        groups[7] = cell("stick", &["stick"]);
        let stock: HashMap<String, u64> = [("oak_planks".to_string(), 1), ("birch_planks".to_string(), 2), ("stick".to_string(), 1)].into();
        let red = missing(&groups, &stock);
        assert_eq!(red, [false, false, false, false, true, false, false, true, false]);
    }
}
