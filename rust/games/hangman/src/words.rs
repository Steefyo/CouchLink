//! The built-in word list: original, family-friendly words and short
//! phrases in categories. The category is shown on the main screen as a hint when a
//! word comes from this list. Letters and spaces only, in lower case here;
//! the game upper-cases them.

pub struct Category {
    pub name: &'static str,
    pub words: &'static [&'static str],
}

pub const LIST: &[Category] = &[
    Category {
        name: "Animals",
        words: &[
            "elephant", "giraffe", "kangaroo", "penguin", "dolphin", "octopus", "crocodile", "hedgehog",
            "squirrel", "butterfly", "ladybird", "flamingo", "cheetah", "gorilla", "hippopotamus", "rhinoceros",
            "zebra", "camel", "panda", "koala", "tortoise", "jellyfish", "seahorse", "starfish", "owl", "eagle",
            "parrot", "peacock", "ostrich", "raccoon", "beaver", "otter", "walrus", "polar bear", "goldfish",
            "hamster", "rabbit", "donkey", "chameleon", "armadillo", "porcupine", "lobster", "woodpecker",
            "hummingbird", "sea lion", "killer whale", "guinea pig", "bumblebee", "caterpillar", "reindeer",
            "llama", "badger",
        ],
    },
    Category {
        name: "Food and drink",
        words: &[
            "pancake", "spaghetti", "sandwich", "pineapple", "strawberry", "watermelon", "chocolate cake",
            "ice cream", "popcorn", "broccoli", "cucumber", "avocado", "blueberry muffin", "apple pie",
            "fish and chips", "hot chocolate", "orange juice", "scrambled eggs", "tomato soup", "pizza",
            "lasagna", "pretzel", "cupcake", "doughnut", "lemonade", "milkshake", "porridge", "cinnamon roll",
            "peanut butter", "strawberry jam", "corn on the cob", "mashed potatoes", "carrot cake",
            "banana bread", "grilled cheese", "fruit salad", "pumpkin soup", "baked beans", "chicken curry",
            "garlic bread", "birthday cake", "raspberry", "mango", "coconut", "cauliflower", "mushroom",
            "honey", "waffles", "cheese on toast", "boiled egg",
        ],
    },
    Category {
        name: "Around the house",
        words: &[
            "toothbrush", "refrigerator", "armchair", "bookshelf", "lampshade", "doormat", "staircase",
            "bathtub", "pillow", "blanket", "alarm clock", "washing machine", "frying pan", "teapot", "kettle",
            "microwave", "curtains", "wardrobe", "chest of drawers", "dining table", "vacuum cleaner",
            "light bulb", "front door", "letterbox", "coat hanger", "laundry basket", "rolling pin",
            "cutting board", "dishwasher", "toaster", "sofa", "mirror", "picture frame", "candle",
            "flower pot", "garden hose", "doorbell", "ironing board", "shower curtain", "bunk bed",
            "rocking chair", "cushion", "teaspoon", "saucepan", "oven glove", "window sill", "radiator",
            "kitchen sink", "remote control", "bedside lamp",
        ],
    },
    Category {
        name: "Sports and games",
        words: &[
            "football", "basketball", "tennis racket", "swimming pool", "skateboard", "cricket bat",
            "hockey stick", "table tennis", "volleyball", "badminton", "golf ball", "marathon", "gymnastics",
            "ice skating", "snowboard", "surfing", "rowing boat", "archery", "karate", "cycling", "chess board",
            "jigsaw puzzle", "hide and seek", "tug of war", "sack race", "hopscotch", "trampoline",
            "bowling alley", "darts", "rugby", "baseball glove", "goalkeeper", "referee", "penalty kick",
            "gold medal", "high jump", "long jump", "relay race", "scoreboard", "finish line", "dodgeball",
            "water polo", "horse riding", "sailing", "fencing", "climbing wall", "playing cards", "marbles",
            "egg and spoon race", "skipping rope",
        ],
    },
    Category {
        name: "Nature and weather",
        words: &[
            "rainbow", "thunderstorm", "waterfall", "volcano", "mountain", "rainforest", "snowflake",
            "hurricane", "sunflower", "daisy", "oak tree", "pine cone", "meadow", "glacier", "desert",
            "island", "river", "lightning", "tornado", "sunshine", "fog", "hailstone", "icicle", "puddle",
            "autumn leaves", "cherry blossom", "seashell", "coral reef", "cactus", "bamboo", "tulip",
            "dandelion", "acorn", "water lily", "cave", "canyon", "avalanche", "breeze", "frost", "thunder",
            "cloud", "sunset", "sunrise", "spring rain", "heatwave", "rock pool", "pebble", "forest", "swamp",
            "sand dune",
        ],
    },
    Category {
        name: "Jobs",
        words: &[
            "firefighter", "astronaut", "teacher", "doctor", "nurse", "dentist", "plumber", "electrician",
            "carpenter", "baker", "chef", "farmer", "pilot", "police officer", "postal worker", "librarian",
            "scientist", "architect", "photographer", "journalist", "mechanic", "gardener", "hairdresser",
            "vet", "zookeeper", "lifeguard", "waiter", "judge", "painter", "sculptor", "musician", "dancer",
            "magician", "clown", "engineer", "programmer", "shopkeeper", "fisherman", "builder", "bus driver",
            "train driver", "lumberjack", "beekeeper", "florist", "tailor", "optician", "pharmacist",
            "detective", "ship captain", "cashier",
        ],
    },
    Category {
        name: "Places and buildings",
        words: &[
            "lighthouse", "castle", "museum", "library", "hospital", "airport", "train station", "supermarket",
            "playground", "cinema", "theatre", "bakery", "post office", "fire station", "school", "university",
            "zoo", "aquarium", "farmhouse", "windmill", "skyscraper", "bridge", "tunnel", "harbour",
            "market square", "amusement park", "campsite", "treehouse", "igloo", "pyramid", "palace",
            "cathedral", "stadium", "town hall", "art gallery", "bus stop", "car park", "garden shed",
            "greenhouse", "barn", "cottage", "log cabin", "beach hut", "ice rink", "police station",
            "restaurant", "cafe", "hotel", "village green", "roundabout",
        ],
    },
    Category {
        name: "Transport",
        words: &[
            "bicycle", "motorbike", "helicopter", "aeroplane", "submarine", "sailing boat", "hot air balloon",
            "double decker bus", "fire engine", "ambulance", "tractor", "steam train", "tram", "taxi", "canoe",
            "kayak", "scooter", "cable car", "ferry", "cruise ship", "speedboat", "yacht", "glider", "lorry",
            "van", "police car", "race car", "tandem", "unicycle", "roller skates", "sledge", "horse and cart",
            "rickshaw", "gondola", "hovercraft", "airship", "monorail", "underground train", "tow truck",
            "dump truck", "cement mixer", "school bus", "camper van", "pedal boat", "raft", "wheelbarrow",
            "pickup truck", "minibus", "steamroller", "digger",
        ],
    },
    Category {
        name: "Music",
        words: &[
            "guitar", "piano", "violin", "trumpet", "drum kit", "saxophone", "flute", "clarinet", "harp", "cello",
            "tambourine", "xylophone", "harmonica", "accordion", "triangle", "bagpipes", "banjo", "ukulele",
            "keyboard", "microphone", "headphones", "orchestra", "choir", "conductor", "lullaby", "melody",
            "rhythm", "concert", "music festival", "rock band", "brass band", "double bass", "trombone", "tuba",
            "recorder", "maracas", "bongo drums", "sheet music", "treble clef", "karaoke", "duet", "encore",
            "loudspeaker", "record player", "jukebox", "metronome", "drumsticks", "music box", "piano lessons",
            "sing along",
        ],
    },
    Category {
        name: "Clothes",
        words: &[
            "raincoat", "wellington boots", "sunglasses", "scarf", "gloves", "mittens", "woolly hat",
            "baseball cap", "trainers", "sandals", "slippers", "pyjamas", "dressing gown", "bow tie", "necktie",
            "waistcoat", "jumper", "cardigan", "hoodie", "jeans", "shorts", "skirt", "dress", "swimsuit",
            "flip flops", "belt", "socks", "earmuffs", "bobble hat", "top hat", "cowboy hat", "apron",
            "overalls", "leggings", "tracksuit", "ballet shoes", "high heels", "wristwatch", "bracelet",
            "necklace", "earrings", "crown", "tiara", "cape", "wedding dress", "school uniform", "zipper",
            "pocket", "collar", "shoelaces",
        ],
    },
    Category {
        name: "Things to do",
        words: &[
            "riding a bike", "baking a cake", "reading a book", "flying a kite", "building a snowman",
            "brushing your teeth", "walking the dog", "painting a picture", "playing the piano", "going camping",
            "making a sandwich", "washing the car", "planting seeds", "telling a joke", "singing in the rain",
            "climbing a tree", "catching a bus", "doing homework", "taking a photo", "watching the stars",
            "skipping stones", "blowing bubbles", "having a picnic", "jumping in puddles", "writing a letter",
            "feeding the ducks", "tying your shoes", "building a fort", "watering the plants",
            "sweeping the floor", "making the bed", "doing a puzzle", "learning to swim", "sending a postcard",
            "going for a walk", "eating breakfast", "packing a suitcase", "riding a horse", "carving a pumpkin",
            "decorating the tree", "roasting marshmallows", "telling a story", "wrapping a present",
            "catching a fish", "whistling a tune", "knitting a scarf", "dancing in the kitchen",
            "setting the table", "counting sheep", "building sandcastles",
        ],
    },
    Category {
        name: "Science and space",
        words: &[
            "telescope", "microscope", "planet", "galaxy", "rocket", "satellite", "comet", "asteroid",
            "black hole", "solar system", "milky way", "space station", "full moon", "shooting star",
            "constellation", "gravity", "magnet", "battery", "electricity", "skeleton", "fossil", "dinosaur",
            "molecule", "atom", "laboratory", "test tube", "experiment", "thermometer", "robot", "computer",
            "light year", "eclipse", "meteor", "crater", "oxygen", "energy", "countdown", "spacesuit",
            "moon landing", "northern lights", "magnifying glass", "compass", "prism", "earthquake",
            "photosynthesis", "periodic table", "calculator", "solar panel", "wind turbine", "lab coat",
        ],
    },
];

/// How many entries the list holds.
pub fn total() -> usize {
    LIST.iter().map(|c| c.words.len()).sum()
}

/// Entry `id` of the flattened list: (category index, word in lower case).
pub fn entry(id: usize) -> (usize, &'static str) {
    let mut i = id;
    for (ci, c) in LIST.iter().enumerate() {
        if i < c.words.len() {
            return (ci, c.words[i]);
        }
        i -= c.words.len();
    }
    panic!("word id {id} out of range");
}
