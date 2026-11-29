//! Every card in Spell Duel, and the three ready-made decks. All names and
//! rules texts are original to CouchLink.
//!
//! Three schools: Ember (fast creatures and burn), Tide (flyers, card draw
//! and sending creatures home) and Grove (big bodies, Guards, Trample,
//! Lifelink and healing). Energy has no colour, so any card costs only its
//! number.

/// Keywords, as bit flags on a card or a creature.
pub const SWIFT: u8 = 1;
pub const GUARD: u8 = 2;
pub const FLYING: u8 = 4;
pub const LIFELINK: u8 = 8;
pub const TRAMPLE: u8 = 16;
pub const KEYWORDS: [(u8, &str); 5] =
    [(SWIFT, "Swift"), (GUARD, "Guard"), (FLYING, "Flying"), (LIFELINK, "Lifelink"), (TRAMPLE, "Trample")];

pub fn keyword_names(kw: u8) -> Vec<&'static str> {
    KEYWORDS.iter().filter(|(k, _)| kw & k != 0).map(|(_, n)| *n).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Creature,
    Spell,
    /// An enchantment: stays in front of its owner for the rest of the game.
    Charm,
}

/// What a card asks its player to aim at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tgt {
    None,
    /// Any creature, or the enemy player.
    Any,
    /// Any creature.
    Creature,
    /// One of your own creatures.
    Own,
    /// An enemy creature with 4 or more attack.
    Big,
}

/// One effect. Effects that need a target use the card's target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eff {
    Damage(i32),
    /// Damage to the enemy player.
    Face(i32),
    /// Damage to each enemy creature.
    Sweep(i32),
    Heal(i32),
    Draw(i32),
    Destroy,
    Bounce,
    /// Every enemy creature back to its owner's hand.
    BounceAll,
    Buff(i32, i32),
    BuffAll(i32, i32),
    Grant(u8),
    GrantAll(u8),
    Summon(&'static str, i32),
    /// An empty energy crystal.
    Ramp(i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub key: &'static str,
    pub name: &'static str,
    /// 0 Ember, 1 Tide, 2 Grove, 3 token.
    pub school: u8,
    pub kind: Kind,
    pub cost: i32,
    pub atk: i32,
    pub hp: i32,
    pub kw: u8,
    pub tgt: Tgt,
    /// On cast (spells) or when it enters (creatures).
    pub fx: &'static [Eff],
    /// Charms: at the start of their owner's turn.
    pub upkeep: &'static [Eff],
    /// Charms: a bonus to their owner's creatures.
    pub aura: (i32, i32),
    pub icon: &'static str,
    /// Rules text. A text starting with `~` is flavour, shown in italics.
    pub text: &'static str,
}

pub const SCHOOLS: [&str; 4] = ["ember", "tide", "grove", "wild"];

const fn unit(key: &'static str, name: &'static str, school: u8, cost: i32, atk: i32, hp: i32, kw: u8, icon: &'static str, text: &'static str) -> Def {
    Def { key, name, school, kind: Kind::Creature, cost, atk, hp, kw, tgt: Tgt::None, fx: &[], upkeep: &[], aura: (0, 0), icon, text }
}

const fn spell(key: &'static str, name: &'static str, school: u8, cost: i32, tgt: Tgt, fx: &'static [Eff], icon: &'static str, text: &'static str) -> Def {
    Def { key, name, school, kind: Kind::Spell, cost, atk: 0, hp: 0, kw: 0, tgt, fx, upkeep: &[], aura: (0, 0), icon, text }
}

const fn charm(key: &'static str, name: &'static str, school: u8, cost: i32, upkeep: &'static [Eff], aura: (i32, i32), icon: &'static str, text: &'static str) -> Def {
    Def { key, name, school, kind: Kind::Charm, cost, atk: 0, hp: 0, kw: 0, tgt: Tgt::None, fx: &[], upkeep, aura, icon, text }
}

impl Def {
    const fn enters(self, tgt: Tgt, fx: &'static [Eff]) -> Def {
        Def { tgt, fx, ..self }
    }
}

const E: u8 = 0;
const T: u8 = 1;
const G: u8 = 2;

pub static CARDS: &[Def] = &[
    // ---------------------------------------------------------------- Ember
    unit("cinder-imp", "Cinder Imp", E, 1, 2, 2, 0, "imp", "~Small, hot and always first in line."),
    unit("spark-runner", "Spark Runner", E, 1, 1, 1, SWIFT, "bolt", ""),
    unit("ash-hound", "Ash Hound", E, 2, 2, 2, SWIFT, "fang", ""),
    unit("kiln-keeper", "Kiln Keeper", E, 2, 1, 4, GUARD, "shield", ""),
    unit("flare-archer", "Flare Archer", E, 2, 2, 1, 0, "arrow", "When it enters, deal 1 damage to any target.").enters(Tgt::Any, &[Eff::Damage(1)]),
    unit("ember-duelist", "Ember Duelist", E, 3, 3, 3, SWIFT, "sword", ""),
    unit("lava-brute", "Lava Brute", E, 3, 4, 3, 0, "fist", "~Thinks with its knuckles."),
    unit("blaze-drake", "Blaze Drake", E, 4, 3, 4, FLYING, "wing", ""),
    unit("forge-champion", "Forge Champion", E, 4, 5, 3, SWIFT, "crown", ""),
    unit("pyre-phoenix", "Pyre Phoenix", E, 5, 4, 3, FLYING | SWIFT, "phoenix", ""),
    unit("magma-titan", "Magma Titan", E, 6, 6, 5, TRAMPLE, "volcano", ""),
    unit("inferno-wyrm", "Inferno Wyrm", E, 7, 6, 6, FLYING, "dragon", "When it enters, deal 1 damage to each enemy creature.").enters(Tgt::None, &[Eff::Sweep(1)]),
    spell("ember-flick", "Ember Flick", E, 1, Tgt::Any, &[Eff::Damage(2)], "flame", "Deal 2 damage to any target."),
    spell("quick-spark", "Quick Spark", E, 2, Tgt::Any, &[Eff::Damage(1), Eff::Draw(1)], "bolt", "Deal 1 damage to any target. Draw a card."),
    spell("hotblood", "Hotblood", E, 2, Tgt::Own, &[Eff::Buff(2, 0), Eff::Grant(SWIFT)], "flame", "Give one of your creatures +2 attack and Swift."),
    spell("scorch-spear", "Scorch Spear", E, 3, Tgt::Creature, &[Eff::Damage(4)], "arrow", "Deal 4 damage to a creature."),
    spell("cinderfall", "Cinderfall", E, 4, Tgt::None, &[Eff::Sweep(2)], "meteor", "Deal 2 damage to each enemy creature."),
    spell("molten-burst", "Molten Burst", E, 5, Tgt::Any, &[Eff::Damage(5)], "burst", "Deal 5 damage to any target."),
    charm("ashen-brazier", "Ashen Brazier", E, 3, &[Eff::Face(1)], (0, 0), "brazier", "At the start of your turn, deal 1 damage to your opponent."),
    charm("pyre-drums", "Pyre Drums", E, 4, &[], (1, 0), "drum", "Your creatures have +1 attack."),
    // ----------------------------------------------------------------- Tide
    unit("mist-wisp", "Mist Wisp", T, 1, 1, 1, FLYING, "swirl", ""),
    unit("reef-sentry", "Reef Sentry", T, 1, 0, 3, GUARD, "shell", ""),
    unit("gull-scout", "Gull Scout", T, 2, 1, 1, FLYING, "feather", "When it enters, draw a card.").enters(Tgt::None, &[Eff::Draw(1)]),
    unit("tidecaller", "Tidecaller", T, 2, 2, 3, 0, "wave", "~The sea always answers. Eventually."),
    unit("sky-skimmer", "Sky Skimmer", T, 3, 2, 3, FLYING, "wing", ""),
    unit("coral-warden", "Coral Warden", T, 3, 2, 5, GUARD, "shield", ""),
    unit("moonlit-ray", "Moonlit Ray", T, 4, 3, 2, FLYING | LIFELINK, "moon", ""),
    unit("wavebinder", "Wavebinder", T, 4, 3, 4, 0, "swirl", "When it enters, you may return a creature to its owner's hand.").enters(Tgt::Creature, &[Eff::Bounce]),
    unit("gale-kite", "Gale Kite", T, 5, 4, 3, FLYING, "wind", ""),
    unit("deep-serpent", "Deep Serpent", T, 5, 4, 6, GUARD, "serpent", ""),
    unit("tempest-roc", "Tempest Roc", T, 6, 5, 5, FLYING, "cloud", "When it enters, draw a card.").enters(Tgt::None, &[Eff::Draw(1)]),
    unit("abyssal-leviathan", "Abyssal Leviathan", T, 7, 6, 7, 0, "eye", "When it enters, draw two cards.").enters(Tgt::None, &[Eff::Draw(2)]),
    spell("recede", "Recede", T, 1, Tgt::Creature, &[Eff::Bounce], "swirl", "Return a creature to its owner's hand."),
    spell("icicle-shard", "Icicle Shard", T, 2, Tgt::Creature, &[Eff::Damage(2), Eff::Draw(1)], "crystal", "Deal 2 damage to a creature. Draw a card."),
    spell("riddle-of-the-deep", "Riddle of the Deep", T, 3, Tgt::None, &[Eff::Draw(2)], "eye", "Draw two cards."),
    spell("gift-of-wings", "Gift of Wings", T, 1, Tgt::Own, &[Eff::Buff(1, 1), Eff::Grant(FLYING)], "feather", "Give one of your creatures +1/+1 and Flying."),
    spell("riptide-grasp", "Riptide Grasp", T, 5, Tgt::Creature, &[Eff::Destroy], "vortex", "Destroy a creature."),
    spell("great-wave", "Great Wave", T, 7, Tgt::None, &[Eff::BounceAll], "wave", "Return every enemy creature to its owner's hand."),
    charm("oracle-pool", "Oracle Pool", T, 4, &[Eff::Draw(1)], (0, 0), "eye", "At the start of your turn, draw an extra card."),
    charm("harbor-calm", "Harbor Calm", T, 3, &[], (0, 2), "anchor", "Your creatures have +2 health."),
    // ---------------------------------------------------------------- Grove
    unit("acorn-sprite", "Acorn Sprite", G, 1, 1, 2, 0, "sprout", "~Every great oak starts somewhere."),
    unit("bramble-boar", "Bramble Boar", G, 2, 3, 2, 0, "tusk", ""),
    unit("moss-turtle", "Moss Turtle", G, 2, 1, 4, GUARD, "shell", ""),
    unit("wild-seer", "Wild Seer", G, 2, 1, 2, 0, "crystal", "When it enters, gain an empty energy crystal.").enters(Tgt::None, &[Eff::Ramp(1)]),
    unit("dawn-stag", "Dawn Stag", G, 3, 2, 3, LIFELINK, "sun", ""),
    unit("ridge-wolf", "Ridge Wolf", G, 3, 3, 3, 0, "fang", "~Hunts in packs of one."),
    unit("seedcaller", "Seedcaller", G, 4, 2, 2, 0, "sprout", "When it enters, summon two 1/1 Saplings.").enters(Tgt::None, &[Eff::Summon("sapling", 2)]),
    unit("ironbark-ent", "Ironbark Ent", G, 4, 2, 6, GUARD, "tree", ""),
    unit("oakheart-bear", "Oakheart Bear", G, 4, 4, 4, TRAMPLE, "claw", ""),
    unit("sunbloom-treant", "Sunbloom Treant", G, 5, 4, 5, LIFELINK, "flower", ""),
    unit("thunderhoof", "Thunderhoof", G, 6, 6, 6, TRAMPLE, "tusk", ""),
    unit("elder-colossus", "Elder Colossus", G, 8, 8, 8, TRAMPLE, "mountain", "~When it wakes, the forest moves with it."),
    spell("sapsurge", "Sapsurge", G, 2, Tgt::Own, &[Eff::Buff(2, 2)], "leaf", "Give one of your creatures +2/+2."),
    spell("spring-mending", "Spring Mending", G, 2, Tgt::None, &[Eff::Heal(5)], "heart", "Gain 5 life."),
    spell("wild-bloom", "Wild Bloom", G, 3, Tgt::None, &[Eff::Ramp(1), Eff::Draw(1)], "flower", "Gain an empty energy crystal. Draw a card."),
    spell("hunters-snare", "Hunter's Snare", G, 3, Tgt::Big, &[Eff::Destroy], "net", "Destroy an enemy creature with 4 or more attack."),
    spell("sapling-swarm", "Sapling Swarm", G, 3, Tgt::None, &[Eff::Summon("sapling", 3)], "sprout", "Summon three 1/1 Saplings."),
    spell("wild-charge", "Wild Charge", G, 6, Tgt::None, &[Eff::BuffAll(2, 1), Eff::GrantAll(TRAMPLE)], "tusk", "Your creatures get +2/+1 and Trample."),
    charm("verdant-shrine", "Verdant Shrine", G, 3, &[Eff::Heal(2)], (0, 0), "flower", "At the start of your turn, gain 2 life."),
    charm("heart-of-the-wild", "Heart of the Wild", G, 4, &[], (1, 1), "heart", "Your creatures have +1/+1."),
    // --------------------------------------------------------------- tokens
    unit("sapling", "Sapling", 3, 0, 1, 1, 0, "sprout", "~A token. It leaves no card behind."),
];

/// Index of a card by key. Panics on an unknown key (a bug in this file).
pub fn card_index(key: &str) -> u16 {
    CARDS.iter().position(|d| d.key == key).unwrap_or_else(|| panic!("unknown card {key}")) as u16
}

pub fn def(c: u16) -> &'static Def {
    &CARDS[c as usize]
}

pub fn is_token(c: u16) -> bool {
    def(c).school == 3
}

pub struct Deck {
    pub name: &'static str,
    pub school: u8,
    pub blurb: &'static str,
    /// Cards shown on the deck picker.
    pub show: [&'static str; 3],
    pub list: &'static [(&'static str, u8)],
}

pub const DECK_SIZE: usize = 30;

pub static DECKS: [Deck; 3] = [
    Deck {
        name: "Wildfire",
        school: E,
        blurb: "Fast and fierce: Swift attackers and burn spells.",
        show: ["ash-hound", "scorch-spear", "inferno-wyrm"],
        list: &[
            ("cinder-imp", 2), ("spark-runner", 2), ("ash-hound", 2), ("kiln-keeper", 1), ("flare-archer", 2),
            ("ember-duelist", 2), ("lava-brute", 2), ("blaze-drake", 2), ("forge-champion", 1), ("pyre-phoenix", 1),
            ("magma-titan", 1), ("inferno-wyrm", 1), ("ember-flick", 2), ("quick-spark", 2), ("hotblood", 1),
            ("scorch-spear", 2), ("cinderfall", 1), ("molten-burst", 1), ("ashen-brazier", 1), ("pyre-drums", 1),
        ],
    },
    Deck {
        name: "Stormcall",
        school: T,
        blurb: "Flyers, extra cards and tricks that send foes home.",
        show: ["moonlit-ray", "riddle-of-the-deep", "abyssal-leviathan"],
        list: &[
            ("mist-wisp", 2), ("reef-sentry", 1), ("gull-scout", 2), ("tidecaller", 2), ("sky-skimmer", 2),
            ("coral-warden", 2), ("moonlit-ray", 2), ("wavebinder", 1), ("gale-kite", 2), ("deep-serpent", 1),
            ("tempest-roc", 1), ("abyssal-leviathan", 1), ("recede", 2), ("icicle-shard", 2), ("riddle-of-the-deep", 2),
            ("gift-of-wings", 1), ("riptide-grasp", 1), ("great-wave", 1), ("oracle-pool", 1), ("harbor-calm", 1),
        ],
    },
    Deck {
        name: "Deep Roots",
        school: G,
        blurb: "Grow big: Guards, Trample, Lifelink and healing.",
        show: ["oakheart-bear", "sapsurge", "elder-colossus"],
        list: &[
            ("acorn-sprite", 2), ("bramble-boar", 2), ("moss-turtle", 2), ("wild-seer", 2), ("dawn-stag", 2),
            ("ridge-wolf", 2), ("seedcaller", 1), ("ironbark-ent", 1), ("oakheart-bear", 2), ("sunbloom-treant", 1),
            ("thunderhoof", 1), ("elder-colossus", 1), ("sapsurge", 2), ("spring-mending", 2), ("wild-bloom", 1),
            ("hunters-snare", 2), ("sapling-swarm", 1), ("wild-charge", 1), ("verdant-shrine", 1), ("heart-of-the-wild", 1),
        ],
    },
];

/// A deck's cards, as indexes into [`CARDS`], unshuffled.
pub fn deck_cards(deck: usize) -> Vec<u16> {
    DECKS[deck].list.iter().flat_map(|&(k, n)| std::iter::repeat(card_index(k)).take(n as usize)).collect()
}
