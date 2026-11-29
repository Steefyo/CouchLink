//! The built-in puzzles: original, family-friendly phrases in categories.
//! Upper case; letters A to Z, spaces, apostrophes, hyphens and `&`. Every
//! puzzle fits the board (four rows of fourteen, see `layout`), and the
//! category is always shown on the main screen.

pub struct Category {
    pub name: &'static str,
    pub puzzles: &'static [&'static str],
}

pub const LIST: &[Category] = &[
    Category {
        name: "Phrase",
        puzzles: &[
            "A PENNY FOR YOUR THOUGHTS", "EASY AS PIE", "BETTER LATE THAN NEVER", "BREAK A LEG",
            "EVERY CLOUD HAS A SILVER LINING", "TIME FLIES WHEN YOU'RE HAVING FUN", "PRACTICE MAKES PERFECT",
            "THE EARLY BIRD CATCHES THE WORM", "ACTIONS SPEAK LOUDER THAN WORDS", "ONCE IN A BLUE MOON",
            "PIECE OF CAKE", "HIT THE NAIL ON THE HEAD", "LET THE CAT OUT OF THE BAG", "UNDER THE WEATHER",
            "THE BALL IS IN YOUR COURT", "NO TIME LIKE THE PRESENT", "SLOW AND STEADY WINS THE RACE",
            "TWO HEADS ARE BETTER THAN ONE", "WHEN PIGS FLY", "ON CLOUD NINE", "BACK TO SQUARE ONE",
            "BETTER SAFE THAN SORRY", "CROSS THAT BRIDGE WHEN WE COME TO IT", "DON'T COUNT YOUR CHICKENS",
            "KEEP YOUR CHIN UP", "LIGHT AT THE END OF THE TUNNEL", "TO MAKE A LONG STORY SHORT",
            "THE MORE THE MERRIER", "GO THE EXTRA MILE", "THINK OUTSIDE THE BOX", "SPILL THE BEANS",
            "A BLESSING IN DISGUISE", "HOME SWEET HOME", "ALL'S WELL THAT ENDS WELL",
            "BITE OFF MORE THAN YOU CAN CHEW", "IT TAKES TWO TO TANGO", "LEARN THE ROPES",
            "WORTH ITS WEIGHT IN GOLD", "FIRST COME FIRST SERVED", "THE SKY IS THE LIMIT",
            "SAVE THE BEST FOR LAST", "RISE AND SHINE", "SLEEP ON IT", "KEEP AN EYE ON THE BALL",
        ],
    },
    Category {
        name: "Thing",
        puzzles: &[
            "A HOT-AIR BALLOON", "TREASURE MAP", "GRANDFATHER CLOCK", "PAPER PLANE", "MAGNIFYING GLASS",
            "TELESCOPE", "SKATEBOARD", "WRISTWATCH", "A MESSAGE IN A BOTTLE", "SNOW GLOBE",
            "A COMPASS THAT POINTS NORTH", "WHEELBARROW", "ROCKING HORSE", "TRAFFIC LIGHT", "STEAM TRAIN",
            "SAILBOAT", "SUNDIAL", "WIND CHIME", "POCKET CALCULATOR", "DIVING BOARD", "HOURGLASS",
            "FIRE ENGINE", "YELLOW SCHOOL BUS", "PAINTBRUSH", "MUSIC BOX", "SUITCASE ON WHEELS",
            "CHESSBOARD", "BICYCLE BELL", "MAGIC WAND", "A MESSY DESK", "WOODEN ROWING BOAT",
            "BIRTHDAY CARD", "STICKY NOTE",
        ],
    },
    Category {
        name: "Things",
        puzzles: &[
            "BUILDING BLOCKS", "FIREWORKS", "SNOWFLAKES", "ROLLER SKATES", "RAIN BOOTS", "SUNGLASSES",
            "SOAP BUBBLES", "MARBLES", "PUZZLE PIECES", "BALLOONS AND STREAMERS", "PENCILS AND CRAYONS",
            "FALLING LEAVES", "SEASHELLS", "HIKING BOOTS", "GARDEN TOOLS", "PLAYING CARDS", "SPARE KEYS",
            "WOOLLY MITTENS", "BOOKS ON A SHELF", "STARS IN THE NIGHT SKY", "BIRTHDAY CANDLES",
        ],
    },
    Category {
        name: "Place",
        puzzles: &[
            "THE PUBLIC LIBRARY", "LIGHTHOUSE", "A SANDY BEACH", "CITY PARK", "TRAIN STATION", "BUS STOP",
            "THE TOP OF A MOUNTAIN", "TREE HOUSE", "FARMERS MARKET", "SCIENCE MUSEUM", "BOWLING ALLEY",
            "ICE RINK", "SWIMMING POOL", "FIRE STATION", "SWEET SHOP", "ROOFTOP GARDEN", "BACKYARD",
            "SCHOOL PLAYGROUND", "AIRPORT LOUNGE", "BAKERY", "CAMPSITE BY THE LAKE", "TOWN SQUARE",
            "THE PETTING ZOO", "TROPICAL ISLAND", "VEGETABLE PATCH", "POST OFFICE", "CORNER SHOP",
            "MOVIE THEATRE",
        ],
    },
    Category {
        name: "On the Map",
        puzzles: &[
            "THE GRAND CANYON", "THE SAHARA DESERT", "MOUNT EVEREST", "THE AMAZON RAINFOREST",
            "THE PACIFIC OCEAN", "NIAGARA FALLS", "THE SWISS ALPS", "ANTARCTICA", "THE GREAT BARRIER REEF",
            "THE RIVER NILE", "THE MEDITERRANEAN SEA", "ICELAND", "NEW ZEALAND", "THE ROCKY MOUNTAINS",
            "THE ARCTIC CIRCLE", "THE DEAD SEA",
        ],
    },
    Category {
        name: "Food & Drink",
        puzzles: &[
            "CHOCOLATE CHIP COOKIES", "SPAGHETTI AND MEATBALLS", "PEANUT BUTTER SANDWICH",
            "STRAWBERRY MILKSHAKE", "HOT CHOCOLATE WITH MARSHMALLOWS", "FRESH ORANGE JUICE",
            "BLUEBERRY PANCAKES", "CHEESE PIZZA", "APPLE CRUMBLE", "VEGETABLE SOUP", "FRUIT SALAD",
            "SCRAMBLED EGGS ON TOAST", "LEMON MERINGUE PIE", "BANANA SPLIT", "GRILLED CHEESE SANDWICH",
            "ICED TEA", "MASHED POTATOES", "CHICKEN NOODLE SOUP", "CORN ON THE COB", "CARROT CAKE",
            "CINNAMON ROLLS", "BUTTERED POPCORN", "GARLIC BREAD", "TOMATO KETCHUP", "BUTTERED TOAST",
            "STRAWBERRIES AND CREAM", "SPARKLING WATER", "FISH AND CHIPS", "PUMPKIN PIE", "MANGO SMOOTHIE",
            "BAKED POTATO", "RICE PUDDING", "CHOCOLATE FUDGE", "VANILLA ICE CREAM", "CHEESE & CRACKERS",
            "WATERMELON SLICES", "BREAD AND BUTTER",
        ],
    },
    Category {
        name: "Person",
        puzzles: &[
            "FIREFIGHTER", "ASTRONAUT", "LIFEGUARD", "MAIL CARRIER", "ZOOKEEPER", "LIBRARIAN",
            "TRAIN DRIVER", "PASTRY CHEF", "LIGHTHOUSE KEEPER", "DENTIST", "ORCHESTRA CONDUCTOR",
            "MAGICIAN", "TIGHTROPE WALKER", "DEEP-SEA DIVER", "WEATHER FORECASTER", "CROSSING GUARD",
            "PIRATE CAPTAIN", "FAIRY GODMOTHER", "SCHOOL TEACHER", "BALLET DANCER", "TOUR GUIDE",
            "BEEKEEPER",
        ],
    },
    Category {
        name: "People",
        puzzles: &[
            "BIRTHDAY GUESTS", "PEN PALS", "CLASSMATES", "TEAMMATES", "GRANDPARENTS", "IDENTICAL TWINS",
            "CAMPERS AROUND THE FIRE", "BAND MEMBERS", "HAPPY CAMPERS", "CHEERING FANS",
            "TOURISTS WITH CAMERAS",
        ],
    },
    Category {
        name: "Around the House",
        puzzles: &[
            "KITCHEN TABLE", "BOOKSHELF", "WASHING MACHINE", "TOASTER", "LAMPSHADE", "DOORMAT",
            "COFFEE TABLE", "BUNK BEDS", "FRIDGE MAGNETS", "SOFA CUSHIONS", "TOOTHBRUSH HOLDER",
            "WOODEN SPOON", "FRYING PAN", "WINDOW BOX", "HALLWAY MIRROR", "LAUNDRY BASKET", "ALARM CLOCK",
            "BATH TOWEL", "CEILING FAN", "FLOWER VASE", "PICTURE FRAME", "VACUUM CLEANER", "CUTTING BOARD",
            "SPICE RACK", "ROCKING CHAIR", "FRONT DOOR", "STAIRCASE", "DISHWASHER", "UMBRELLA STAND",
            "TEA KETTLE", "HAIR DRYER", "DOORBELL",
        ],
    },
    Category {
        name: "Before & After",
        puzzles: &[
            "APPLE PIE CHART", "SCHOOL BUS STOP", "BIRTHDAY CAKE WALK", "FIRE TRUCK DRIVER",
            "ICE CREAM CHEESE", "SNOW DAY TRIP", "HOT DOG HOUSE", "POST OFFICE CHAIR",
            "SUNDAY MORNING COFFEE", "TABLE TENNIS BALL", "WATER BOTTLE CAP", "GREEN TEA PARTY",
            "TRAFFIC LIGHT BULB", "BOOK CLUB SANDWICH", "ROCKING CHAIR LIFT", "PAPER PLANE TICKET",
            "FRUIT SALAD BOWL", "RACE CAR WASH", "TREASURE CHEST OF DRAWERS", "PIGGY BANK HOLIDAY",
            "BUBBLE BATH TOWEL", "BEACH BALL GOWN", "COUNTRY ROAD TRIP", "FAMILY TREE HOUSE",
            "BIRTHDAY PARTY HAT", "CHOCOLATE CHIP SHOP", "ORANGE JUICE BOX", "KITCHEN TABLE MANNERS",
        ],
    },
    Category {
        name: "Rhyme Time",
        puzzles: &[
            "FUNNY BUNNY", "NIGHT LIGHT", "SNAIL MAIL", "BRAIN DRAIN", "A MOUSE IN THE HOUSE",
            "FLOWER POWER", "THE NAME GAME", "A GOAT IN A BOAT", "A BEE IN A TREE", "FAIR SHARE",
            "MEET AND GREET", "WEAR AND TEAR", "NIGHT FLIGHT", "SNACK PACK", "FUN IN THE SUN",
            "SWEET TREAT", "THE TOWN CLOWN", "A PLANE IN THE RAIN", "A BEAR IN A CHAIR", "SPACE RACE",
            "LOOSE GOOSE",
        ],
    },
    Category {
        name: "Event",
        puzzles: &[
            "BIRTHDAY PARTY", "SCHOOL TALENT SHOW", "FAMILY REUNION", "GARDEN PICNIC", "FIREWORKS DISPLAY",
            "BAKE SALE", "SCIENCE FAIR", "SPORTS DAY", "SLEEPOVER", "GRADUATION DAY",
            "NEW YEAR'S EVE COUNTDOWN", "SURPRISE PARTY", "CAMPING TRIP", "FIRST DAY OF SCHOOL",
            "WEDDING ANNIVERSARY", "HARVEST FESTIVAL", "CHARITY FUN RUN",
        ],
    },
    Category {
        name: "Fun & Games",
        puzzles: &[
            "HIDE AND SEEK", "TUG OF WAR", "HOPSCOTCH", "MUSICAL CHAIRS", "SKIPPING ROPE",
            "BUILDING A SANDCASTLE", "FLYING A KITE", "CHARADES", "BOARD GAME NIGHT", "CARD TRICKS",
            "PILLOW FIGHT", "TREASURE HUNT", "THREE-LEGGED RACE", "SIMON SAYS", "DOMINOES",
            "JIGSAW PUZZLE", "WATER BALLOON FIGHT", "CROSSWORD PUZZLE", "SPOT THE DIFFERENCE",
            "TIC-TAC-TOE", "ROLLER COASTER RIDE",
        ],
    },
    Category {
        name: "Living Thing",
        puzzles: &[
            "GIRAFFE", "BUMBLEBEE", "SUNFLOWER", "OAK TREE", "GOLDFISH", "HUMMINGBIRD", "POLAR BEAR",
            "SEA TURTLE", "VENUS FLYTRAP", "EMPEROR PENGUIN", "GOLDEN RETRIEVER", "CATERPILLAR",
            "KANGAROO", "OCTOPUS", "DANDELION", "WEEPING WILLOW",
        ],
    },
    Category {
        name: "What Are You Doing?",
        puzzles: &[
            "BAKING BREAD", "WALKING THE DOG", "READING A GOOD BOOK", "RIDING A BICYCLE", "PLANTING SEEDS",
            "WASHING THE DISHES", "BUILDING A SNOWMAN", "SINGING IN THE SHOWER", "CATCHING A WAVE",
            "TYING MY SHOELACES", "PAINTING A PICTURE", "FOLDING LAUNDRY", "WATERING THE PLANTS",
            "JUGGLING", "WRITING A LETTER", "TAKING A NAP",
        ],
    },
];

/// Number of puzzles in the list.
pub fn total() -> usize {
    LIST.iter().map(|c| c.puzzles.len()).sum()
}

/// Puzzle `id` (0-based across all categories): its category index and text.
pub fn entry(id: usize) -> (usize, &'static str) {
    let mut i = id;
    for (ci, c) in LIST.iter().enumerate() {
        if i < c.puzzles.len() {
            return (ci, c.puzzles[i]);
        }
        i -= c.puzzles.len();
    }
    panic!("no puzzle {id}");
}
