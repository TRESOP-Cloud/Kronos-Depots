pub const APP_ID: u32 = 1938090;

pub struct Item {
    pub id: &'static str,
    pub depots: &'static [(u32, u64)],
}

pub const MODES: &[Item] = &[
    Item {
        id: "wz",
        depots: &[
            (2278284, 4057137807799911775),
        ],
    },
    Item {
        id: "cp",
        depots: &[
            (4098669, 6526385639908902861),
            (4098668, 70898899935997720),
            (4085132, 2186653859153498824),
            (5092426, 4988215358019026924),
            (4085129, 6368288161973800695),
        ],
    },
    Item {
        id: "mp",
        depots: &[
            (4085128, 4481592489556551884),
            (4085127, 6329265834529252883),
            (4085111, 7609476797596275912),
            (4085098, 6211860833867871078),
            (5092425, 1355830956517463092),
        ],
    },
    Item {
        id: "zm",
        depots: &[
            (4085097, 8274763178703616603),
            (4085096, 5321560636191814492),
            (4085079, 3873151052960831502),
            (4085077, 7779915912462183087),
            (5092424, 4535629253245344069),
        ],
    },
];

pub const LANGS: &[Item] = &[
    Item {
        id: "it",
        depots: &[
            (4098665, 3722002992346234916),
            (2278288, 1856890904760248562),
            (1938096, 5320454335404488233),
            (4085093, 2799534235224287311),
            (4085124, 7416230853127747337),
        ],
    },
    Item {
        id: "es",
        depots: &[
            (4085123, 2641092487233374007),
            (4085092, 1221215426539261078),
            (1938097, 8538886908680449359),
            (2278289, 3895107258877174280),
            (4098664, 5363862101053351994),
        ],
    },
    Item {
        id: "mx",
        depots: &[
            (4085119, 5842699432237208389),
            (4085088, 1777388116841270379),
            (1962664, 2077392998675736848),
            (2228971, 4048505656804721158),
            (4098661, 6713210238337038157),
        ],
    },
    Item {
        id: "fr",
        depots: &[
            (4085126, 8539228801015406691),
            (4085095, 7624564147129433540),
            (1938094, 5057772349641266072),
            (4098667, 6747148847787052336),
            (2278286, 8546673368606133484),
        ],
    },
    Item {
        id: "de",
        depots: &[
            (4098666, 2346214869825928490),
            (2278287, 3220233176011080089),
            (1938095, 6524275887817180363),
            (4085094, 2769827250973770951),
            (4085125, 7055579467614242716),
        ],
    },
    Item {
        id: "pl",
        depots: &[
            (4085135, 689875198990458448),
            (2228976, 4124185823227990343),
            (1962669, 4706784482187741826),
            (4085083, 7995869061409690505),
            (4085114, 3896098903450736410),
        ],
    },
    Item {
        id: "br",
        depots: &[
            (4098662, 8013577166048479842),
            (2170979, 1950689207524516642),
            (1938099, 2136262248433500198),
            (4085089, 404908195939882504),
            (4085121, 3063351343753107988),
        ],
    },
    Item {
        id: "ru",
        depots: &[
            (4085134, 1025333522906945384),
            (2228977, 7014668225878070334),
            (2014030, 4575215445304222267),
            (4085082, 9057670042958371301),
            (4085113, 8530620462701138208),
        ],
    },
    Item {
        id: "ar",
        depots: &[
            (4085137, 9058762585134471083),
            (2228974, 1577392383650563229),
            (1962667, 9117027541123161870),
            (4085085, 9083278435625672163),
            (4085116, 1878166073478063737),
        ],
    },
    Item {
        id: "ko",
        depots: &[
            (4098663, 1231522264909407155),
            (2316851, 653532509980881731),
            (1938098, 153291919543494402),
            (4085091, 723768180690284635),
            (4085122, 2649554885079839078),
        ],
    },
    Item {
        id: "ja",
        depots: &[
            (4085136, 3795874551149663438),
            (2228975, 5655387924179151451),
            (1962668, 2426693068960696110),
            (4085084, 5260986120888257640),
            (4085115, 221600882484472751),
        ],
    },
    Item {
        id: "zh",
        depots: &[
            (4085138, 5819704621029866221),
            (2228973, 5707657203316770686),
            (1962666, 8827238215976851465),
            (4085086, 1522620968925805752),
            (4085117, 6761532112723983381),
        ],
    },
    Item {
        id: "tw",
        depots: &[
            (4085139, 7283474817282295065),
            (2228972, 375355952300985049),
            (1962665, 4186125340525914864),
            (4085087, 4916489065571523663),
            (4085118, 7464159696059884055),
        ],
    },
    Item {
        id: "th",
        depots: &[
            (4085133, 5267611056842453913),
            (2228978, 1223537520067800519),
            (2021995, 907775133299320063),
            (4085081, 3271257159657518469),
            (4085112, 7893141386532832016),
        ],
    },
];

pub const REGIONAL: &[&[(u32, &str)]] = &[
    &[(4085132, "world"), (4085129, "gulf")],
    &[(4085111, "world"), (4085098, "gulf")],
    &[(4085079, "world"), (4085077, "gulf")],
];

pub const JAPAN: &[(u32, u64, u32)] = &[
    (4085131, 6871102994144510017, 4085129),
    (4085099, 7284314367446853084, 4085098),
    (4085078, 8838569592210562495, 4085077),
];

pub const NOT_IN_EVERY_EDITION: &[u32] = &[5092426, 5092425, 5092424];

pub const MODE_BUTTONS: &[&str] = &["cp", "mp", "zm", "wz"];

pub fn find(id: &str) -> Option<&'static Item> {
    MODES.iter().chain(LANGS.iter()).find(|i| i.id == id)
}

pub fn region(depot: u32) -> Option<&'static str> {
    let japan = JAPAN.iter().any(|j| j.0 == depot).then_some("japan");
    REGIONAL.iter().copied().flatten().find(|r| r.0 == depot).map(|r| r.1).or(japan)
}

pub fn versions(depot: u32) -> Vec<(u32, u64)> {
    let group = REGIONAL.iter().find(|g| g.iter().any(|r| r.0 == depot)).copied().unwrap_or_default();
    MODES.iter().flat_map(|i| i.depots).copied().filter(|d| d.0 != depot && group.iter().any(|r| r.0 == d.0)).collect()
}

pub fn japan(mode: &str) -> Option<(u32, u64)> {
    let last = |j: &(u32, u64, u32)| find(mode).is_some_and(|i| i.depots.iter().any(|d| d.0 == j.2));
    JAPAN.iter().find(|j| last(j)).map(|j| (j.0, j.1))
}

pub fn japan_for(depot: u32) -> Option<(u32, u64)> {
    let mode = MODES.iter().find(|i| i.depots.iter().any(|d| d.0 == depot))?;
    japan(mode.id).filter(|_| !versions(depot).is_empty())
}

pub fn with_japan(item: &Item) -> Vec<(u32, u64)> {
    let after = |d: u32| JAPAN.iter().find(|j| j.2 == d).map(|j| (j.0, j.1));
    item.depots.iter().flat_map(|d| [Some(*d), after(d.0)]).flatten().collect()
}

pub fn every() -> Vec<(u32, u64)> {
    let mut all: Vec<(u32, u64)> = MODES.iter().chain(LANGS).flat_map(with_japan).collect();
    all.sort_by_key(|d| place_of(d.0));
    all.dedup();
    all
}

pub fn copies(mode: &str) -> Vec<(u32, &'static str)> {
    let theirs = |d: u32| find(mode).is_some_and(|i| i.depots.iter().any(|x| x.0 == d));
    REGIONAL.iter().copied().flatten().copied().filter(|r| theirs(r.0)).collect()
}

pub fn can_be_refused(depot: u32) -> bool {
    NOT_IN_EVERY_EDITION.contains(&depot) || !versions(depot).is_empty()
}

pub fn place_of(depot: u32) -> usize {
    MODES.iter().chain(LANGS).flat_map(with_japan).position(|d| d.0 == depot).unwrap_or(usize::MAX)
}

pub fn page(depot: u32) -> Option<String> {
    let known = place_of(depot) != usize::MAX;
    known.then(|| format!("https://steamdb.info/depot/{depot}/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_versions_belong_to_one_mode() {
        for g in REGIONAL {
            let mode = MODES.iter().find(|m| m.depots.iter().any(|d| d.0 == g[0].0)).unwrap();
            assert!(g.iter().all(|r| mode.depots.iter().any(|d| d.0 == r.0)));
            assert_eq!(versions(g[0].0).len(), g.len() - 1);
        }
        let ready = [(4085131, 4085129), (4085099, 4085098), (4085078, 4085077)];
        assert!(JAPAN.is_empty() || JAPAN.iter().map(|j| (j.0, j.2)).eq(ready));
        assert!(JAPAN.iter().all(|j| j.1 != 0 && region(j.0) == Some("japan") && MODES.iter().all(|m| m.depots.iter().all(|d| d.0 != j.0))));
        for (n, mode) in [(0, "cp"), (1, "mp"), (2, "zm")] {
            assert!(find(mode).unwrap().depots.iter().any(|d| d.0 == NOT_IN_EVERY_EDITION[n]));
            assert_eq!(copies(mode).iter().map(|c| c.1).collect::<Vec<_>>(), ["world", "gulf"]);
        }
        assert!(versions(4085096).is_empty() && region(4085096).is_none());
        assert_eq!((versions(4085079), region(4085077)), (vec![(4085077, 7779915912462183087)], Some("gulf")));
    }

    #[test]
    fn only_listed_depots_have_a_page() {
        assert_eq!(page(2278284).as_deref(), Some("https://steamdb.info/depot/2278284/"));
        assert_eq!(page(1), None);
    }
}
