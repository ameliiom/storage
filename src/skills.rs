#![allow(unexpected_cfgs)]
//! The comforts earned in the Skills tree Organization, with no code tie to Skills: an unlocked
//! node gives the player a vanilla tag (`/tag`) that Storage reads (`storage.find`,
//! `storage.quick_deposit`, `storage.low_stock`, `storage.auto_sort`, `storage.inventory`,
//! `storage.peek`, `storage.furnace`, `storage.network.<n>`), Skills earns tree experience from Storage's own
//! statistic, and the tree ships as a data file only Skills reads. Without Skills, the server's
//! `all_comforts` setting opens them.
use crate::payloads::{Comfort, Near, comfort};
use crate::kit;
use crate::server;
#[allow(unused_imports)]
use mod_api::prelude::*;
use mod_api::{IPayloadContext, PlayerRef, Registrar, ServerHost, StatType};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The tag that lights the chests holding an item.
pub const FIND: &str = "storage.find";
/// The tag that shows the button emptying the inventory into storage.
pub const EMPTY: &str = "storage.quick_deposit";
/// The tag that lets a recipe-book click at a crafting table take its ingredients from the chests.
pub const CRAFT: &str = "storage.craft";
/// The tag that sorts a network when its chest closes after something moved.
pub const AUTO_SORT: &str = "storage.auto_sort";
/// The tag that shows the chests within reach beside the player's own inventory.
pub const INVENTORY: &str = "storage.inventory";
/// The tag that lets pinned entries keep a minimum, marked red below it.
pub const LOW_STOCK: &str = "storage.low_stock";
/// The tag that shows a shulker box's slots in its tooltip (sent to the client as `Perks`).
pub const PEEK: &str = "storage.peek";
/// The tag that opens a shulker box from the bag with a right-click (the node after Peek).
pub const OPEN_BOX: &str = "storage.open_box";
/// The tag that lets furnaces touching a network take from it and put results back.
pub const FURNACE: &str = "storage.furnace";
/// The comforts a view reports, a bit each in this order (`View::comforts`).
pub const COMFORTS: [&str; 5] = [FIND, EMPTY, AUTO_SORT, INVENTORY, LOW_STOCK];

/// Tags `storage.network.<n>`: how many containers a chest shows together; 16 without any.
const NETWORK: &str = "storage.network.";
const NETWORK_START: usize = 16;
const NETWORK_MAX: usize = 4096;
/// `storage:items_moved`: every item a player moves through the storage panel.
const MOVED: &str = "items_moved";
/// How long found chests glow, in server ticks, and how often they puff.
const GLOW_TICKS: u32 = 200;
const GLOW_EVERY: u32 = 10;

pub fn register(r: &mut dyn Registrar) {
    if let Err(e) = r.register_custom_stat(MOVED) {
        eprintln!("[storage] declaring statistic {MOVED}: {e}");
    }
}

/// Whether a player has the comfort `tag`.
pub fn has(host: &dyn ServerHost, p: PlayerRef, tag: &str) -> bool {
    kit::comforts::read(host, crate::MOD_ID, p, |tags, all| all || kit::comforts::has(tags, tag))
}

/// How many containers a player's chests show together.
pub fn network(host: &dyn ServerHost, p: PlayerRef) -> usize {
    kit::comforts::read(host, crate::MOD_ID, p, |tags, all| if all { NETWORK_MAX } else { network_of(tags) })
}

/// The largest `storage.network.<n>` among `tags`, at least the start.
fn network_of(tags: &[String]) -> usize {
    kit::comforts::best(tags, NETWORK, NETWORK_MAX).max(NETWORK_START)
}

/// Counts moved items toward Organization's experience.
pub fn moved(host: &mut dyn ServerHost, p: PlayerRef, n: u64) {
    let amount = n.min(i32::MAX as u64) as i32;
    if !p.award_stat(host, StatType::Custom, &format!("{}:{MOVED}", crate::MOD_ID), amount) {
        eprintln!("[storage] could not award {MOVED}");
    }
}

/// The `Perks` bits each player was last sent.
static SENT: Mutex<BTreeMap<u128, i32>> = Mutex::new(BTreeMap::new());

/// Tells each player's client which client-side comforts it has, when that changed (a send that
/// fails, too early after joining, is tried again next time).
pub fn send_perks(host: &mut dyn ServerHost) {
    let Some(token) = crate::payloads::PERKS.get() else { return };
    for p in host.players().server_players() {
        let bits = [(PEEK, crate::payloads::perk::PEEK), (OPEN_BOX, crate::payloads::perk::OPEN_BOX)]
            .into_iter()
            .filter(|(tag, _)| has(&*host, p, tag))
            .fold(0, |b, (_, bit)| b | bit);
        let sent = SENT.lock().unwrap_or_else(|e| e.into_inner()).get(&p.uuid()).copied();
        if sent == Some(bits) {
            continue;
        }
        if token.send(host, p, &crate::payloads::Perks { bits: mod_api::VarInt(bits) }).is_ok() {
            SENT.lock().unwrap_or_else(|e| e.into_inner()).insert(p.uuid(), bits);
        }
    }
}

/// A player left: their next join is told again.
pub fn forget(uuid: u128) {
    SENT.lock().unwrap_or_else(|e| e.into_inner()).remove(&uuid);
}

struct Glow {
    dimension: String,
    at: Vec<[i32; 3]>,
    left: u32,
}

static GLOWS: Mutex<Vec<Glow>> = Mutex::new(Vec::new());

fn glows<R>(f: impl FnOnce(&mut Vec<Glow>) -> R) -> R {
    f(&mut GLOWS.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn comfort(request: Comfort, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let p: PlayerRef = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    match request.kind.0 {
        comfort::FIND if has(&*host, p, FIND) => {
            if let Some((dimension, held)) = server::holders(&*host, p.uuid(), request.index.0, &request.id) {
                // With Team, Find is a Team ping (one meaning: "look here, everyone"); without
                // it, the chests glow.
                if !team_ping(host, p, &dimension, &held) {
                    let at = held.into_iter().map(|(pos, _)| pos).collect();
                    glows(|g| g.push(Glow { dimension, at, left: GLOW_TICKS }));
                }
            }
        }
        comfort::EMPTY if has(&*host, p, EMPTY) => server::empty(host, p),
        // Tidy sorts what the screen shows: the chests and the bag.
        comfort::SORT => {
            server::sort_chests(host, p);
            server::sort_bag(host, p);
        }
        comfort::MATCH => server::deposit_matching(host, p),
        comfort::RESTOCK => server::restock(host, p),
        comfort::BAG => server::sort_bag(host, p),
        comfort::STASH => server::stash(host, p),
        _ => {}
    }
    Ok(())
}

pub fn near(request: Near, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let p: PlayerRef = cx.player().map_err(|e| format!("{e:?}"))?;
    let host = cx.server_host().map_err(|e| format!("{e:?}"))?;
    server::near(host, p, request.open);
    Ok(())
}

/// The chest holding the most (ties: the nearest, first in walk order).
#[cfg_attr(not(feature = "team"), allow(dead_code))]
pub fn most_held(held: &[([i32; 3], u64)]) -> Option<[i32; 3]> {
    held.iter().fold(None, |best: Option<([i32; 3], u64)>, &(pos, n)| match best {
        Some((_, b)) if b >= n => best,
        _ => Some((pos, n)),
    }).map(|(pos, _)| pos)
}

/// With Team installed, Find sends Team's own "look here" marker (its loot ping, the chest's
/// icon, in the player's colour) over the chest holding the most, to every player, through Team's
/// marker sender (`team::payloads::SHOW`). False without Team, or when nothing was sent.
#[allow(unused_variables)]
fn team_ping(host: &mut dyn ServerHost, p: PlayerRef, dimension: &str, held: &[([i32; 3], u64)]) -> bool {
    #[cfg(feature = "team")]
    {
        use team::payloads::{Marker, PingKind, SHOW};
        let (Some(show), Some(at)) = (SHOW.get(), most_held(held)) else { return false };
        let Some(level) = host.level(dimension) else { return false };
        use mod_api::{BlockMetadata, HostBlockStates};
        let meta = host.block_states();
        let block = level.block_state(&*host, at).and_then(|s| meta.name(s.block()).ok().map(str::to_owned));
        let marker = Marker {
            owner: p.name(&*host).unwrap_or_default(),
            kind: PingKind::Loot,
            x: f64::from(at[0]) + 0.5,
            y: f64::from(at[1]) + 1.0,
            z: f64::from(at[2]) + 0.5,
            entity: None,
            block,
            dimension: dimension.to_owned(),
        };
        let mut sent = false;
        for to in host.players().server_players() {
            sent |= show.send(host, to, &marker).is_ok();
        }
        return sent;
    }
    #[allow(unreachable_code)]
    false
}

/// Each server tick: found chests puff glowing particles for everyone to see.
pub fn tick(host: &mut dyn ServerHost, ticks: u32) {
    if !ticks.is_multiple_of(GLOW_EVERY) {
        return;
    }
    let lit: Vec<(String, Vec<[i32; 3]>)> = glows(|g| {
        g.retain_mut(|x| {
            x.left = x.left.saturating_sub(GLOW_EVERY);
            x.left > 0
        });
        g.iter().map(|x| (x.dimension.clone(), x.at.clone())).collect()
    });
    for (dimension, at) in lit {
        for [x, y, z] in at {
            let line = format!(
                "execute in {dimension} run particle minecraft:glow {:.1} {:.1} {:.1} 0.35 0.35 0.35 0 6 force",
                x as f64 + 0.5,
                y as f64 + 0.6,
                z as f64 + 0.5
            );
            host.commands().run_command(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_marks_the_chest_holding_the_most() {
        assert_eq!(most_held(&[]), None);
        assert_eq!(most_held(&[([0, 0, 0], 5), ([1, 0, 0], 64), ([2, 0, 0], 64)]), Some([1, 0, 0]));
        assert_eq!(most_held(&[([3, 1, 2], 1)]), Some([3, 1, 2]));
    }

    #[test]
    fn the_biggest_network_tag_wins_within_bounds() {
        let t = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(network_of(&t(&[])), 16);
        assert_eq!(network_of(&t(&["storage.find", "storage.network.64"])), 64);
        assert_eq!(network_of(&t(&["storage.network.64", "storage.network.1024"])), 1024);
        assert_eq!(network_of(&t(&["storage.network.8"])), 16);
        assert_eq!(network_of(&t(&["storage.network.99999", "storage.network.x"])), 4096);
    }

    /// The tree file and this code name the same tags: every tag perk in the shipped
    /// Organization tree is one Storage reads, and every comfort Storage reads is in the tree.
    #[test]
    fn the_shipped_tree_gives_exactly_the_tags_storage_reads() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/storage/skills/organization.json");
        let tree: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let given: Vec<String> = tree["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|n| n["perks"].as_array().unwrap().iter())
            .filter_map(|p| p["tag"].as_str().map(str::to_owned))
            .collect();
        for tag in &given {
            let read = COMFORTS.contains(&tag.as_str()) || [CRAFT, PEEK, FURNACE, OPEN_BOX].contains(&tag.as_str()) || kit::comforts::is_level(tag, &[NETWORK]);
            assert!(read, "the tree gives {tag}, which Storage never reads");
        }
        for wanted in COMFORTS.into_iter().chain([CRAFT, PEEK, FURNACE, OPEN_BOX]) {
            assert!(given.iter().any(|t| t == wanted), "no node gives {wanted}");
        }
        assert!(given.iter().any(|t| network_of(std::slice::from_ref(t)) > NETWORK_START));
    }
}
