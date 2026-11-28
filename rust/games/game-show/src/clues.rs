//! The clue bank: original, family-friendly, factual clues. Every clue has
//! one right answer and three plausible wrong ones. Within a category the
//! clues get harder from the first (100) to the fifth (500).

pub struct Clue {
    pub q: &'static str,
    pub a: &'static str,
    pub w: [&'static str; 3],
}

pub struct Category {
    pub name: &'static str,
    pub clues: [Clue; 5],
}

pub struct FinalClue {
    pub cat: &'static str,
    pub clue: Clue,
}

const fn c(q: &'static str, a: &'static str, w0: &'static str, w1: &'static str, w2: &'static str) -> Clue {
    Clue { q, a, w: [w0, w1, w2] }
}

pub const BANK: &[Category] = &[
    Category { name: "Space", clues: [
        c("Earth travels around this star once a year.", "The Sun", "Polaris", "Sirius", "Betelgeuse"),
        c("This planet is famous for its bright, wide rings.", "Saturn", "Mars", "Mercury", "Venus"),
        c("The largest planet in our solar system.", "Jupiter", "Saturn", "Neptune", "Uranus"),
        c("Olympus Mons, the tallest volcano known in the solar system, rises on this planet.", "Mars", "Venus", "Mercury", "Earth"),
        c("In 1969 this mission carried the first people to walk on the Moon.", "Apollo 11", "Apollo 13", "Gemini 4", "Vostok 1"),
    ] },
    Category { name: "Animal Kingdom", clues: [
        c("The largest animal known to have ever lived.", "Blue whale", "African elephant", "Whale shark", "Giraffe"),
        c("A group of lions is called this.", "A pride", "A pack", "A herd", "A school"),
        c("The only mammals capable of true powered flight.", "Bats", "Flying squirrels", "Sugar gliders", "Flying lemurs"),
        c("This fish's skeleton is made of cartilage instead of bone.", "Shark", "Salmon", "Tuna", "Goldfish"),
        c("This sea animal has three hearts and blue blood.", "Octopus", "Jellyfish", "Starfish", "Sea turtle"),
    ] },
    Category { name: "Food & Drink", clues: [
        c("Guacamole is made mostly from this fruit.", "Avocado", "Lime", "Tomato", "Green pepper"),
        c("Sushi rice is traditionally seasoned with this.", "Rice vinegar", "Soy sauce", "Lemon juice", "Coconut milk"),
        c("Picked by hand from crocus flowers, this is the most expensive spice by weight.", "Saffron", "Vanilla", "Cardamom", "Turmeric"),
        c("Traditional Parmesan cheese is made from this animal's milk.", "Cow", "Goat", "Sheep", "Buffalo"),
        c("Tofu is made by curdling the milk of this bean.", "Soybean", "Chickpea", "Lentil", "Mung bean"),
    ] },
    Category { name: "World Geography", clues: [
        c("The largest ocean on Earth.", "Pacific", "Atlantic", "Indian", "Arctic"),
        c("On a map, this country looks like a boot.", "Italy", "Greece", "Spain", "Portugal"),
        c("The capital city of Australia.", "Canberra", "Sydney", "Melbourne", "Perth"),
        c("The largest hot desert in the world.", "Sahara", "Gobi", "Kalahari", "Atacama"),
        c("Mount Everest sits on the border between Nepal and this country.", "China", "India", "Bhutan", "Pakistan"),
    ] },
    Category { name: "Human Body", clues: [
        c("This organ pumps blood around your body.", "Heart", "Lungs", "Liver", "Kidneys"),
        c("A full set of adult teeth, wisdom teeth included, has this many.", "32", "28", "24", "36"),
        c("The largest organ of the human body.", "Skin", "Liver", "Brain", "Lungs"),
        c("The smallest bone in the human body is found here.", "In the ear", "In the toe", "In the nose", "In the finger"),
        c("These blood cells carry oxygen from the lungs around the body.", "Red blood cells", "White blood cells", "Platelets", "Nerve cells"),
    ] },
    Category { name: "Music", clues: [
        c("A standard modern one of these has 88 keys.", "Piano", "Harp", "Accordion", "Xylophone"),
        c("A standard guitar has this many strings.", "6", "4", "5", "8"),
        c("This composer kept writing music after losing his hearing, including his Ninth Symphony.", "Beethoven", "Mozart", "Bach", "Chopin"),
        c("In sheet music, 'forte' tells you to play this way.", "Loudly", "Softly", "Quickly", "Slowly"),
        c("Flutes, oboes and clarinets belong to this section of the orchestra.", "Woodwinds", "Brass", "Strings", "Percussion"),
    ] },
    Category { name: "Sports", clues: [
        c("A soccer team has this many players on the field.", "11", "9", "10", "12"),
        c("In tennis, a score of zero is called this.", "Love", "Nil", "Duck", "Blank"),
        c("The Olympic Games began in ancient times in this country.", "Greece", "Italy", "Egypt", "Turkey"),
        c("In golf, finishing a hole one stroke under par is called this.", "A birdie", "An eagle", "A bogey", "An albatross"),
        c("A perfect game in ten-pin bowling scores this many points.", "300", "200", "250", "100"),
    ] },
    Category { name: "Inventions", clues: [
        c("Alexander Graham Bell patented this device in 1876.", "Telephone", "Light bulb", "Radio", "Television"),
        c("The Wright brothers made the first powered airplane flight in this country.", "United States", "France", "England", "Germany"),
        c("Around 1450, Johannes Gutenberg built this machine in Germany.", "Printing press", "Steam engine", "Telescope", "Pendulum clock"),
        c("He discovered penicillin in 1928.", "Alexander Fleming", "Louis Pasteur", "Joseph Lister", "Edward Jenner"),
        c("This Scottish engineer's improved steam engine helped power the Industrial Revolution.", "James Watt", "George Stephenson", "Robert Fulton", "Isambard Brunel"),
    ] },
    Category { name: "Words", clues: [
        c("The opposite of 'ancient'.", "Modern", "Antique", "Elderly", "Classic"),
        c("A word that means the same as another word.", "Synonym", "Antonym", "Homonym", "Acronym"),
        c("The English alphabet has this many letters.", "26", "24", "28", "25"),
        c("More people speak this as their first language than any other.", "Mandarin Chinese", "English", "Spanish", "Hindi"),
        c("A word that reads the same backwards, like 'level' or 'kayak'.", "Palindrome", "Anagram", "Homophone", "Oxymoron"),
    ] },
    Category { name: "Ancient World", clues: [
        c("The ancient Egyptians built these huge stone tombs at Giza.", "Pyramids", "Ziggurats", "Pagodas", "Obelisks"),
        c("The everyday language of ancient Rome.", "Latin", "Greek", "Etruscan", "Aramaic"),
        c("This Roman town was buried by the eruption of Mount Vesuvius in 79 AD.", "Pompeii", "Carthage", "Troy", "Sparta"),
        c("By tradition, this Greek poet composed the Iliad and the Odyssey.", "Homer", "Plato", "Aristotle", "Sophocles"),
        c("The Rosetta Stone helped scholars learn to read these.", "Egyptian hieroglyphs", "Mayan glyphs", "Babylonian cuneiform", "Norse runes"),
    ] },
    Category { name: "Oceans", clues: [
        c("The Great Barrier Reef is built mostly by these tiny animals.", "Corals", "Sponges", "Oysters", "Sea urchins"),
        c("The largest fish in the sea.", "Whale shark", "Great white shark", "Blue whale", "Manta ray"),
        c("The deepest known point in the ocean lies in this trench.", "Mariana Trench", "Puerto Rico Trench", "Java Trench", "Tonga Trench"),
        c("The daily rise and fall of the tides is caused mostly by the pull of this.", "The Moon", "The Sun", "The wind", "Earth's spin"),
        c("This warm current flows from the Gulf of Mexico up the Atlantic towards Europe.", "Gulf Stream", "Humboldt Current", "Kuroshio Current", "Benguela Current"),
    ] },
    Category { name: "Numbers", clues: [
        c("A hexagon has this many sides.", "6", "5", "7", "8"),
        c("12 times 12.", "144", "124", "132", "156"),
        c("The Roman numeral C stands for this number.", "100", "50", "500", "1,000"),
        c("The only even prime number.", "2", "4", "0", "6"),
        c("Pi, rounded to two decimal places.", "3.14", "3.41", "3.16", "3.12"),
    ] },
    Category { name: "Art", clues: [
        c("Mixing blue and yellow paint makes this colour.", "Green", "Purple", "Orange", "Brown"),
        c("Leonardo da Vinci's famous portrait that hangs in the Louvre.", "Mona Lisa", "The Starry Night", "The Scream", "The Birth of Venus"),
        c("Vincent van Gogh was born in this country.", "Netherlands", "France", "Belgium", "Germany"),
        c("He painted the ceiling of the Sistine Chapel.", "Michelangelo", "Raphael", "Donatello", "Botticelli"),
        c("Pablo Picasso helped found this art style built from geometric shapes.", "Cubism", "Impressionism", "Surrealism", "Pop art"),
    ] },
    Category { name: "Plants", clues: [
        c("Plants take in this gas from the air to make their food.", "Carbon dioxide", "Oxygen", "Nitrogen", "Helium"),
        c("The process plants use to turn sunlight into food.", "Photosynthesis", "Respiration", "Pollination", "Germination"),
        c("The world's tallest living trees grow along the coast of California.", "Redwoods", "Oaks", "Baobabs", "Palms"),
        c("The green pigment in leaves.", "Chlorophyll", "Carotene", "Melanin", "Keratin"),
        c("Vanilla comes from the seed pods of this kind of plant.", "Orchid", "Lily", "Palm", "Bamboo"),
    ] },
    Category { name: "Weather", clues: [
        c("This instrument measures temperature.", "Thermometer", "Barometer", "Anemometer", "Hygrometer"),
        c("A rainbow appears when sunlight shines through these.", "Raindrops", "Snowflakes", "Hailstones", "Dust clouds"),
        c("Called a hurricane in the Atlantic, this storm has another name in the western Pacific.", "Typhoon", "Tornado", "Monsoon", "Blizzard"),
        c("This scale rates tornadoes from EF0 to EF5.", "Enhanced Fujita", "Richter", "Beaufort", "Saffir-Simpson"),
        c("The lowest layer of the atmosphere, where nearly all weather happens.", "Troposphere", "Stratosphere", "Mesosphere", "Thermosphere"),
    ] },
    Category { name: "Storybook", clues: [
        c("In the fairy tale, she leaves a glass slipper behind at the ball.", "Cinderella", "Snow White", "Rapunzel", "Sleeping Beauty"),
        c("In the tale, this girl wanders into the home of three bears.", "Goldilocks", "Little Red Riding Hood", "Gretel", "Thumbelina"),
        c("In Lewis Carroll's story, Alice follows this animal down a hole.", "White Rabbit", "Cheshire Cat", "March Hare", "Dormouse"),
        c("He wrote the play Romeo and Juliet.", "William Shakespeare", "Charles Dickens", "Christopher Marlowe", "Geoffrey Chaucer"),
        c("In Jules Verne's novel, Captain Nemo commands this submarine.", "Nautilus", "Neptune", "Leviathan", "Poseidon"),
    ] },
    Category { name: "Science Lab", clues: [
        c("Pure water freezes at this temperature in degrees Celsius.", "0", "32", "10", "-10"),
        c("H2O is the chemical formula for this.", "Water", "Hydrogen peroxide", "Table salt", "Ozone"),
        c("The chemical symbol Au stands for this metal.", "Gold", "Silver", "Aluminium", "Copper"),
        c("The most common gas in Earth's atmosphere.", "Nitrogen", "Oxygen", "Carbon dioxide", "Argon"),
        c("This scientist developed the theory of relativity.", "Albert Einstein", "Isaac Newton", "Niels Bohr", "Galileo Galilei"),
    ] },
    Category { name: "Flags & Capitals", clues: [
        c("The capital city of France.", "Paris", "Lyon", "Marseille", "Nice"),
        c("This country's flag is a red circle on a white background.", "Japan", "China", "Bangladesh", "South Korea"),
        c("The capital city of Canada.", "Ottawa", "Toronto", "Vancouver", "Montreal"),
        c("The flag of this Nordic country is a white cross on red.", "Denmark", "Norway", "Sweden", "Finland"),
        c("The capital city of Brazil.", "Brasilia", "Rio de Janeiro", "Sao Paulo", "Salvador"),
    ] },
];

pub const FINALS: &[FinalClue] = &[
    FinalClue { cat: "Planets", clue: c("This planet spins on its side, its axis tipped over by about 98 degrees.", "Uranus", "Neptune", "Saturn", "Venus") },
    FinalClue { cat: "Continents", clue: c("The only continent with no permanent human residents.", "Antarctica", "Australia", "Europe", "South America") },
    FinalClue { cat: "Fast Animals", clue: c("The fastest land animal on Earth.", "Cheetah", "Pronghorn", "Lion", "Greyhound") },
    FinalClue { cat: "Famous Ships", clue: c("This ocean liner sank on its first voyage in 1912 after hitting an iceberg.", "Titanic", "Lusitania", "Britannic", "Mayflower") },
    FinalClue { cat: "Skeletons", clue: c("The number of bones in a typical adult human body.", "206", "186", "212", "230") },
    FinalClue { cat: "Latin", clue: c("The Latin word 'aqua' means this.", "Water", "Air", "Blue", "Light") },
    FinalClue { cat: "Speed of Light", clue: c("Light travels about this many kilometres every second.", "300,000", "30,000", "3,000,000", "150,000") },
    FinalClue { cat: "Nobel Prizes", clue: c("She was the first person to win Nobel Prizes in two different sciences.", "Marie Curie", "Ada Lovelace", "Rosalind Franklin", "Lise Meitner") },
];
