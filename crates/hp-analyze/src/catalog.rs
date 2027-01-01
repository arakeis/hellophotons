//! Catalogue intégré : les 110 objets de Messier et une soixantaine d'objets NGC/IC célèbres.
//!
//! Données saisies par nous à partir des listes publiques (catalogue de Messier, NGC/IC).
//! Chaque objet a un nom courant en français, des noms d'usage (souvent anglais, tels qu'on les
//! écrit dans les logiciels d'acquisition), sa nature et sa constellation.
//!
//! **La recherche** : on cherche d'abord une désignation (`M51`, `M 51`, `Messier 51`, `NGC5194`,
//! `IC 434`, `B33`), puis un nom (`Whirlpool`, `Tourbillon`), sans tenir compte des accents ni
//! des majuscules.

use hp_core::ObjectKind;

/// Nature précise d'un objet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    Galaxy,
    GlobularCluster,
    OpenCluster,
    /// Nuage d'étoiles ou astérisme : un groupe d'étoiles sans lien physique.
    StarCloud,
    EmissionNebula,
    ReflectionNebula,
    DarkNebula,
    PlanetaryNebula,
    SupernovaRemnant,
    DoubleStar,
}

impl Nature {
    pub fn message_code(self) -> &'static str {
        use Nature::*;
        match self {
            Galaxy => "identify.nature.galaxy",
            GlobularCluster => "identify.nature.globularCluster",
            OpenCluster => "identify.nature.openCluster",
            StarCloud => "identify.nature.starCloud",
            EmissionNebula => "identify.nature.emissionNebula",
            ReflectionNebula => "identify.nature.reflectionNebula",
            DarkNebula => "identify.nature.darkNebula",
            PlanetaryNebula => "identify.nature.planetaryNebula",
            SupernovaRemnant => "identify.nature.supernovaRemnant",
            DoubleStar => "identify.nature.doubleStar",
        }
    }

    pub fn kind(self) -> ObjectKind {
        use Nature::*;
        match self {
            Galaxy => ObjectKind::Galaxy,
            GlobularCluster | OpenCluster | StarCloud => ObjectKind::Cluster,
            EmissionNebula | ReflectionNebula | DarkNebula | PlanetaryNebula | SupernovaRemnant => ObjectKind::Nebula,
            DoubleStar => ObjectKind::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        use Nature::*;
        match self {
            Galaxy => "galaxie",
            GlobularCluster => "amas globulaire",
            OpenCluster => "amas ouvert",
            StarCloud => "nuage d'étoiles",
            EmissionNebula => "nébuleuse en émission",
            ReflectionNebula => "nébuleuse par réflexion",
            DarkNebula => "nébuleuse obscure",
            PlanetaryNebula => "nébuleuse planétaire",
            SupernovaRemnant => "rémanent de supernova",
            DoubleStar => "étoile double",
        }
    }
}

/// Un objet du catalogue.
#[derive(Debug)]
pub struct CatalogEntry {
    /// Numéro Messier, s'il y en a un.
    pub messier: Option<u16>,
    /// Désignations NGC, IC ou Barnard (« NGC 5194 », « IC 434 »), la principale d'abord.
    pub ids: &'static [&'static str],
    /// Nom courant en français (vide s'il n'y en a pas).
    pub name: &'static str,
    /// Autres noms d'usage, souvent anglais.
    pub aliases: &'static [&'static str],
    pub nature: Nature,
    pub constellation: &'static str,
}

impl CatalogEntry {
    /// « M 51 » pour un objet Messier, sinon la première désignation.
    pub fn designation(&self) -> String {
        match self.messier {
            Some(n) => format!("M {n}"),
            None => self.ids.first().copied().unwrap_or(self.name).to_string(),
        }
    }

    /// La désignation NGC/IC d'un objet Messier.
    pub fn other_designation(&self) -> Option<String> {
        self.messier.and(self.ids.first()).map(|s| s.to_string())
    }
}

/// Cherche un objet à partir du texte de l'en-tête (`OBJECT`).
pub fn lookup(text: &str) -> Option<&'static CatalogEntry> {
    let t = normalize(text);
    if let Some((cat, num)) = designation(&t) {
        let found = CATALOG.iter().find(|e| match cat {
            "M" => e.messier == Some(num as u16),
            _ => e.ids.iter().any(|id| designation(&normalize(id)) == Some((cat, num))),
        });
        if found.is_some() {
            return found;
        }
    }
    // Par le nom : le plus long nom contenu dans le texte l'emporte (« Petite nébuleuse de l'Haltère »
    // avant « nébuleuse de l'Haltère »).
    let squeezed: String = t.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    CATALOG
        .iter()
        .flat_map(|e| {
            std::iter::once(e.name)
                .chain(e.aliases.iter().copied())
                .map(move |n| (e, n))
        })
        .map(|(e, n)| {
            (
                e,
                normalize(n)
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .collect::<String>(),
            )
        })
        .filter(|(_, n)| n.len() >= 3 && squeezed.contains(n.as_str()))
        .max_by_key(|(_, n)| n.len())
        .map(|(e, _)| e)
}

/// Majuscules sans accents : « Nébuleuse de l'Œil » → « NEBULEUSE DE L'OEIL ».
fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'à' | 'â' | 'ä' | 'À' | 'Â' | 'Ä' => out.push('A'),
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => out.push('E'),
            'î' | 'ï' | 'Î' | 'Ï' => out.push('I'),
            'ó' | 'Ó' | 'ô' | 'ö' | 'Ô' | 'Ö' => out.push('O'),
            'ù' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => out.push('U'),
            'ç' | 'Ç' => out.push('C'),
            'œ' | 'Œ' => out.push_str("OE"),
            '’' => out.push('\''),
            _ => out.extend(c.to_uppercase()),
        }
    }
    out
}

/// Trouve la première désignation dans un texte normalisé : (« M », 51), (« NGC », 5194)…
fn designation(t: &str) -> Option<(&'static str, u32)> {
    const PREFIXES: [(&str, &str); 6] = [
        ("MESSIER", "M"),
        ("BARNARD", "B"),
        ("NGC", "NGC"),
        ("IC", "IC"),
        ("M", "M"),
        ("B", "B"),
    ];
    for (start, _) in t.char_indices() {
        // Une désignation commence en début de mot, même après un séparateur Unicode.
        if t[..start].ends_with(char::is_alphanumeric) {
            continue;
        }
        let rest = &t[start..];
        for (word, cat) in PREFIXES {
            let Some(after) = rest.strip_prefix(word) else { continue };
            let after = after.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.'));
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            let next = after[digits.len()..].chars().next();
            if !digits.is_empty() && !next.is_some_and(char::is_alphanumeric) {
                return digits.parse().ok().map(|n| (cat, n));
            }
        }
    }
    None
}

use Nature::*;

/// Raccourci de saisie pour les objets de Messier.
const fn m(
    n: u16,
    ids: &'static [&'static str],
    name: &'static str,
    aliases: &'static [&'static str],
    nature: Nature,
    constellation: &'static str,
) -> CatalogEntry {
    CatalogEntry {
        messier: Some(n),
        ids,
        name,
        aliases,
        nature,
        constellation,
    }
}

/// Raccourci de saisie pour les autres objets.
const fn o(
    ids: &'static [&'static str],
    name: &'static str,
    aliases: &'static [&'static str],
    nature: Nature,
    constellation: &'static str,
) -> CatalogEntry {
    CatalogEntry {
        messier: None,
        ids,
        name,
        aliases,
        nature,
        constellation,
    }
}

#[rustfmt::skip]
pub static CATALOG: &[CatalogEntry] = &[
    m(1, &["NGC 1952"], "Nébuleuse du Crabe", &["Crab Nebula"], SupernovaRemnant, "Taureau"),
    m(2, &["NGC 7089"], "", &[], GlobularCluster, "Verseau"),
    m(3, &["NGC 5272"], "", &[], GlobularCluster, "Chiens de chasse"),
    m(4, &["NGC 6121"], "", &[], GlobularCluster, "Scorpion"),
    m(5, &["NGC 5904"], "", &[], GlobularCluster, "Serpent"),
    m(6, &["NGC 6405"], "Amas du Papillon", &["Butterfly Cluster"], OpenCluster, "Scorpion"),
    m(7, &["NGC 6475"], "Amas de Ptolémée", &["Ptolemy Cluster"], OpenCluster, "Scorpion"),
    m(8, &["NGC 6523"], "Nébuleuse de la Lagune", &["Lagoon Nebula"], EmissionNebula, "Sagittaire"),
    m(9, &["NGC 6333"], "", &[], GlobularCluster, "Ophiuchus"),
    m(10, &["NGC 6254"], "", &[], GlobularCluster, "Ophiuchus"),
    m(11, &["NGC 6705"], "Amas du Canard sauvage", &["Wild Duck Cluster"], OpenCluster, "Écu de Sobieski"),
    m(12, &["NGC 6218"], "", &[], GlobularCluster, "Ophiuchus"),
    m(13, &["NGC 6205"], "Grand amas d'Hercule", &["Hercules Cluster", "Great Globular Cluster"], GlobularCluster, "Hercule"),
    m(14, &["NGC 6402"], "", &[], GlobularCluster, "Ophiuchus"),
    m(15, &["NGC 7078"], "", &[], GlobularCluster, "Pégase"),
    m(16, &["NGC 6611"], "Nébuleuse de l'Aigle", &["Eagle Nebula", "Pillars of Creation", "Piliers de la création"], EmissionNebula, "Serpent"),
    m(17, &["NGC 6618"], "Nébuleuse Oméga", &["Omega Nebula", "Swan Nebula", "Nébuleuse du Cygne"], EmissionNebula, "Sagittaire"),
    m(18, &["NGC 6613"], "", &[], OpenCluster, "Sagittaire"),
    m(19, &["NGC 6273"], "", &[], GlobularCluster, "Ophiuchus"),
    m(20, &["NGC 6514"], "Nébuleuse Trifide", &["Trifid Nebula"], EmissionNebula, "Sagittaire"),
    m(21, &["NGC 6531"], "", &[], OpenCluster, "Sagittaire"),
    m(22, &["NGC 6656"], "", &[], GlobularCluster, "Sagittaire"),
    m(23, &["NGC 6494"], "", &[], OpenCluster, "Sagittaire"),
    m(24, &["IC 4715"], "Nuage stellaire du Sagittaire", &["Sagittarius Star Cloud"], StarCloud, "Sagittaire"),
    m(25, &["IC 4725"], "", &[], OpenCluster, "Sagittaire"),
    m(26, &["NGC 6694"], "", &[], OpenCluster, "Écu de Sobieski"),
    m(27, &["NGC 6853"], "Nébuleuse de l'Haltère", &["Dumbbell Nebula", "Dumbbell"], PlanetaryNebula, "Petit Renard"),
    m(28, &["NGC 6626"], "", &[], GlobularCluster, "Sagittaire"),
    m(29, &["NGC 6913"], "", &[], OpenCluster, "Cygne"),
    m(30, &["NGC 7099"], "", &[], GlobularCluster, "Capricorne"),
    m(31, &["NGC 224"], "Galaxie d'Andromède", &["Andromeda Galaxy", "Andromeda"], Galaxy, "Andromède"),
    m(32, &["NGC 221"], "", &[], Galaxy, "Andromède"),
    m(33, &["NGC 598"], "Galaxie du Triangle", &["Triangulum Galaxy", "Triangulum"], Galaxy, "Triangle"),
    m(34, &["NGC 1039"], "", &[], OpenCluster, "Persée"),
    m(35, &["NGC 2168"], "", &[], OpenCluster, "Gémeaux"),
    m(36, &["NGC 1960"], "", &[], OpenCluster, "Cocher"),
    m(37, &["NGC 2099"], "", &[], OpenCluster, "Cocher"),
    m(38, &["NGC 1912"], "", &[], OpenCluster, "Cocher"),
    m(39, &["NGC 7092"], "", &[], OpenCluster, "Cygne"),
    m(40, &[], "Winnecke 4", &[], DoubleStar, "Grande Ourse"),
    m(41, &["NGC 2287"], "", &[], OpenCluster, "Grand Chien"),
    m(42, &["NGC 1976"], "Grande nébuleuse d'Orion", &["Orion Nebula", "Nébuleuse d'Orion"], EmissionNebula, "Orion"),
    m(43, &["NGC 1982"], "Nébuleuse de De Mairan", &["De Mairan"], EmissionNebula, "Orion"),
    m(44, &["NGC 2632"], "Amas de la Ruche", &["Beehive Cluster", "Praesepe"], OpenCluster, "Cancer"),
    m(45, &[], "Pléiades", &["Pleiades", "Seven Sisters"], OpenCluster, "Taureau"),
    m(46, &["NGC 2437"], "", &[], OpenCluster, "Poupe"),
    m(47, &["NGC 2422"], "", &[], OpenCluster, "Poupe"),
    m(48, &["NGC 2548"], "", &[], OpenCluster, "Hydre"),
    m(49, &["NGC 4472"], "", &[], Galaxy, "Vierge"),
    m(50, &["NGC 2323"], "", &[], OpenCluster, "Licorne"),
    m(51, &["NGC 5194"], "Galaxie du Tourbillon", &["Whirlpool Galaxy", "Whirlpool"], Galaxy, "Chiens de chasse"),
    m(52, &["NGC 7654"], "", &[], OpenCluster, "Cassiopée"),
    m(53, &["NGC 5024"], "", &[], GlobularCluster, "Chevelure de Bérénice"),
    m(54, &["NGC 6715"], "", &[], GlobularCluster, "Sagittaire"),
    m(55, &["NGC 6809"], "", &[], GlobularCluster, "Sagittaire"),
    m(56, &["NGC 6779"], "", &[], GlobularCluster, "Lyre"),
    m(57, &["NGC 6720"], "Nébuleuse de l'Anneau", &["Ring Nebula"], PlanetaryNebula, "Lyre"),
    m(58, &["NGC 4579"], "", &[], Galaxy, "Vierge"),
    m(59, &["NGC 4621"], "", &[], Galaxy, "Vierge"),
    m(60, &["NGC 4649"], "", &[], Galaxy, "Vierge"),
    m(61, &["NGC 4303"], "", &[], Galaxy, "Vierge"),
    m(62, &["NGC 6266"], "", &[], GlobularCluster, "Ophiuchus"),
    m(63, &["NGC 5055"], "Galaxie du Tournesol", &["Sunflower Galaxy"], Galaxy, "Chiens de chasse"),
    m(64, &["NGC 4826"], "Galaxie de l'Œil noir", &["Black Eye Galaxy"], Galaxy, "Chevelure de Bérénice"),
    m(65, &["NGC 3623"], "", &[], Galaxy, "Lion"),
    m(66, &["NGC 3627"], "", &[], Galaxy, "Lion"),
    m(67, &["NGC 2682"], "", &[], OpenCluster, "Cancer"),
    m(68, &["NGC 4590"], "", &[], GlobularCluster, "Hydre"),
    m(69, &["NGC 6637"], "", &[], GlobularCluster, "Sagittaire"),
    m(70, &["NGC 6681"], "", &[], GlobularCluster, "Sagittaire"),
    m(71, &["NGC 6838"], "", &[], GlobularCluster, "Flèche"),
    m(72, &["NGC 6981"], "", &[], GlobularCluster, "Verseau"),
    m(73, &["NGC 6994"], "", &[], StarCloud, "Verseau"),
    m(74, &["NGC 628"], "Galaxie Fantôme", &["Phantom Galaxy"], Galaxy, "Poissons"),
    m(75, &["NGC 6864"], "", &[], GlobularCluster, "Sagittaire"),
    m(76, &["NGC 650", "NGC 651"], "Petite nébuleuse de l'Haltère", &["Little Dumbbell"], PlanetaryNebula, "Persée"),
    m(77, &["NGC 1068"], "", &[], Galaxy, "Baleine"),
    m(78, &["NGC 2068"], "", &[], ReflectionNebula, "Orion"),
    m(79, &["NGC 1904"], "", &[], GlobularCluster, "Lièvre"),
    m(80, &["NGC 6093"], "", &[], GlobularCluster, "Scorpion"),
    m(81, &["NGC 3031"], "Galaxie de Bode", &["Bode's Galaxy", "Bode"], Galaxy, "Grande Ourse"),
    m(82, &["NGC 3034"], "Galaxie du Cigare", &["Cigar Galaxy"], Galaxy, "Grande Ourse"),
    m(83, &["NGC 5236"], "Galaxie du Moulinet austral", &["Southern Pinwheel"], Galaxy, "Hydre"),
    m(84, &["NGC 4374"], "", &[], Galaxy, "Vierge"),
    m(85, &["NGC 4382"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(86, &["NGC 4406"], "", &[], Galaxy, "Vierge"),
    m(87, &["NGC 4486"], "", &["Virgo A"], Galaxy, "Vierge"),
    m(88, &["NGC 4501"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(89, &["NGC 4552"], "", &[], Galaxy, "Vierge"),
    m(90, &["NGC 4569"], "", &[], Galaxy, "Vierge"),
    m(91, &["NGC 4548"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(92, &["NGC 6341"], "", &[], GlobularCluster, "Hercule"),
    m(93, &["NGC 2447"], "", &[], OpenCluster, "Poupe"),
    m(94, &["NGC 4736"], "", &[], Galaxy, "Chiens de chasse"),
    m(95, &["NGC 3351"], "", &[], Galaxy, "Lion"),
    m(96, &["NGC 3368"], "", &[], Galaxy, "Lion"),
    m(97, &["NGC 3587"], "Nébuleuse du Hibou", &["Owl Nebula"], PlanetaryNebula, "Grande Ourse"),
    m(98, &["NGC 4192"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(99, &["NGC 4254"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(100, &["NGC 4321"], "", &[], Galaxy, "Chevelure de Bérénice"),
    m(101, &["NGC 5457"], "Galaxie du Moulinet", &["Pinwheel Galaxy"], Galaxy, "Grande Ourse"),
    m(102, &["NGC 5866"], "Galaxie du Fuseau", &["Spindle Galaxy"], Galaxy, "Dragon"),
    m(103, &["NGC 581"], "", &[], OpenCluster, "Cassiopée"),
    m(104, &["NGC 4594"], "Galaxie du Sombrero", &["Sombrero Galaxy", "Sombrero"], Galaxy, "Vierge"),
    m(105, &["NGC 3379"], "", &[], Galaxy, "Lion"),
    m(106, &["NGC 4258"], "", &[], Galaxy, "Chiens de chasse"),
    m(107, &["NGC 6171"], "", &[], GlobularCluster, "Ophiuchus"),
    m(108, &["NGC 3556"], "", &["Surfboard Galaxy"], Galaxy, "Grande Ourse"),
    m(109, &["NGC 3992"], "", &[], Galaxy, "Grande Ourse"),
    m(110, &["NGC 205"], "", &[], Galaxy, "Andromède"),
    // Objets NGC, IC et Barnard célèbres, hémisphères nord et sud.
    o(&["NGC 7000"], "Nébuleuse de l'Amérique du Nord", &["North America Nebula", "North America"], EmissionNebula, "Cygne"),
    o(&["IC 5070", "IC 5067"], "Nébuleuse du Pélican", &["Pelican Nebula"], EmissionNebula, "Cygne"),
    o(&["NGC 6960"], "Petite dentelle du Cygne", &["Western Veil", "Witch's Broom", "Voile ouest"], SupernovaRemnant, "Cygne"),
    o(&["NGC 6992", "NGC 6995", "IC 1340"], "Grande dentelle du Cygne", &["Eastern Veil", "Veil Nebula", "Dentelles du Cygne", "Voile est"], SupernovaRemnant, "Cygne"),
    o(&["NGC 6888"], "Nébuleuse du Croissant", &["Crescent Nebula"], EmissionNebula, "Cygne"),
    o(&["IC 5146"], "Nébuleuse du Cocon", &["Cocoon Nebula"], EmissionNebula, "Cygne"),
    o(&["NGC 6826"], "Nébuleuse clignotante", &["Blinking Planetary"], PlanetaryNebula, "Cygne"),
    o(&["NGC 7635"], "Nébuleuse de la Bulle", &["Bubble Nebula"], EmissionNebula, "Cassiopée"),
    o(&["NGC 281"], "Nébuleuse Pac-Man", &["Pacman Nebula", "Pac-Man"], EmissionNebula, "Cassiopée"),
    o(&["IC 1805"], "Nébuleuse du Cœur", &["Heart Nebula"], EmissionNebula, "Cassiopée"),
    o(&["IC 1848"], "Nébuleuse de l'Âme", &["Soul Nebula"], EmissionNebula, "Cassiopée"),
    o(&["NGC 7380"], "Nébuleuse du Sorcier", &["Wizard Nebula"], EmissionNebula, "Céphée"),
    o(&["IC 1396"], "Nébuleuse de la Trompe d'éléphant", &["Elephant's Trunk", "Elephant Trunk"], EmissionNebula, "Céphée"),
    o(&["NGC 7023"], "Nébuleuse de l'Iris", &["Iris Nebula"], ReflectionNebula, "Céphée"),
    o(&["NGC 6946"], "Galaxie du Feu d'artifice", &["Fireworks Galaxy"], Galaxy, "Céphée"),
    o(&["NGC 869", "NGC 884"], "Double amas de Persée", &["Double Cluster"], OpenCluster, "Persée"),
    o(&["NGC 1499"], "Nébuleuse Californie", &["California Nebula"], EmissionNebula, "Persée"),
    o(&["IC 405"], "Nébuleuse de l'Étoile flamboyante", &["Flaming Star Nebula"], EmissionNebula, "Cocher"),
    o(&["IC 410"], "Nébuleuse des Têtards", &["Tadpoles Nebula", "Tadpoles"], EmissionNebula, "Cocher"),
    o(&["NGC 2237", "NGC 2238", "NGC 2239", "NGC 2244", "NGC 2246"], "Nébuleuse de la Rosette", &["Rosette Nebula", "Rosette"], EmissionNebula, "Licorne"),
    o(&["NGC 2264"], "Nébuleuse du Cône", &["Cone Nebula", "Christmas Tree Cluster", "Arbre de Noël"], EmissionNebula, "Licorne"),
    o(&["IC 2177"], "Nébuleuse de la Mouette", &["Seagull Nebula"], EmissionNebula, "Licorne"),
    o(&["IC 434", "B 33"], "Nébuleuse de la Tête de Cheval", &["Horsehead Nebula", "Horsehead"], DarkNebula, "Orion"),
    o(&["NGC 2024"], "Nébuleuse de la Flamme", &["Flame Nebula"], EmissionNebula, "Orion"),
    o(&["NGC 1977"], "Nébuleuse de l'Homme qui court", &["Running Man Nebula"], ReflectionNebula, "Orion"),
    o(&["NGC 2174"], "Nébuleuse de la Tête de singe", &["Monkey Head Nebula"], EmissionNebula, "Orion"),
    o(&["IC 2118"], "Nébuleuse de la Tête de sorcière", &["Witch Head Nebula"], ReflectionNebula, "Éridan"),
    o(&["IC 443"], "Nébuleuse de la Méduse", &["Jellyfish Nebula"], SupernovaRemnant, "Gémeaux"),
    o(&["NGC 2392"], "Nébuleuse de l'Esquimau", &["Eskimo Nebula", "Clownface"], PlanetaryNebula, "Gémeaux"),
    o(&["NGC 2359"], "Casque de Thor", &["Thor's Helmet"], EmissionNebula, "Grand Chien"),
    o(&["NGC 7293"], "Nébuleuse de l'Hélice", &["Helix Nebula"], PlanetaryNebula, "Verseau"),
    o(&["NGC 7662"], "Boule de neige bleue", &["Blue Snowball"], PlanetaryNebula, "Andromède"),
    o(&["NGC 6543"], "Nébuleuse de l'Œil de chat", &["Cat's Eye Nebula"], PlanetaryNebula, "Dragon"),
    o(&["NGC 891"], "", &[], Galaxy, "Andromède"),
    o(&["NGC 253"], "Galaxie du Sculpteur", &["Sculptor Galaxy", "Silver Coin"], Galaxy, "Sculpteur"),
    o(&["NGC 4565"], "Galaxie de l'Aiguille", &["Needle Galaxy"], Galaxy, "Chevelure de Bérénice"),
    o(&["NGC 4631"], "Galaxie de la Baleine", &["Whale Galaxy"], Galaxy, "Chiens de chasse"),
    o(&["NGC 2403"], "", &[], Galaxy, "Girafe"),
    o(&["NGC 3628"], "Galaxie du Hamburger", &["Hamburger Galaxy"], Galaxy, "Lion"),
    o(&["NGC 7331"], "", &[], Galaxy, "Pégase"),
    o(&["NGC 1300"], "", &[], Galaxy, "Éridan"),
    o(&["NGC 1365"], "Grande galaxie barrée du Fourneau", &["Great Barred Spiral"], Galaxy, "Fourneau"),
    o(&["NGC 5128"], "Centaurus A", &["Centaurus A", "Cen A"], Galaxy, "Centaure"),
    o(&["NGC 5139"], "Oméga du Centaure", &["Omega Centauri"], GlobularCluster, "Centaure"),
    o(&["NGC 104"], "47 Toucan", &["47 Tucanae", "47 Tuc"], GlobularCluster, "Toucan"),
    o(&["NGC 292"], "Petit Nuage de Magellan", &["Small Magellanic Cloud", "SMC"], Galaxy, "Toucan"),
    o(&[], "Grand Nuage de Magellan", &["Large Magellanic Cloud", "LMC"], Galaxy, "Dorade"),
    o(&["NGC 2070"], "Nébuleuse de la Tarentule", &["Tarantula Nebula", "30 Doradus"], EmissionNebula, "Dorade"),
    o(&["NGC 3372"], "Nébuleuse de la Carène", &["Carina Nebula", "Eta Carinae Nebula"], EmissionNebula, "Carène"),
    o(&["NGC 3324"], "Falaises cosmiques", &["Cosmic Cliffs", "Gabriela Mistral"], EmissionNebula, "Carène"),
    o(&[], "Westerlund 2", &["Westerlund 2"], OpenCluster, "Carène"),
    o(&["IC 2944"], "Nébuleuse du Poulet qui court", &["Running Chicken Nebula"], EmissionNebula, "Centaure"),
    o(&["NGC 6302"], "Nébuleuse du Papillon", &["Butterfly Nebula", "Bug Nebula"], PlanetaryNebula, "Scorpion"),
    o(&["NGC 6334"], "Nébuleuse de la Patte de chat", &["Cat's Paw Nebula"], EmissionNebula, "Scorpion"),
    o(&["NGC 6357"], "Nébuleuse du Homard", &["Lobster Nebula", "War and Peace Nebula"], EmissionNebula, "Scorpion"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn des(t: &str) -> Option<String> {
        lookup(t).map(|e| e.designation())
    }

    #[test]
    fn messier_complet() {
        for n in 1..=110u16 {
            assert_eq!(CATALOG.iter().filter(|e| e.messier == Some(n)).count(), 1, "M{n}");
        }
    }

    #[test]
    fn designations_ecrites_de_plusieurs_facons() {
        for t in [
            "M51",
            "M 51",
            "m51",
            "Messier 51",
            "M51 (synthese)",
            "NGC5194",
            "ngc 5194",
            "M_51",
            "M-51 LRGB",
        ] {
            assert_eq!(des(t).as_deref(), Some("M 51"), "{t}");
        }
        assert_eq!(des("NGC 7000").as_deref(), Some("NGC 7000"));
        assert_eq!(des("IC434").as_deref(), Some("IC 434"));
        assert_eq!(des("B33").as_deref(), Some("IC 434"));
        assert_eq!(des("NGC 884").as_deref(), Some("NGC 869"));
        assert_eq!(des("Rosette NGC2244").as_deref(), Some("NGC 2237"));
    }

    #[test]
    fn designations_unicode() {
        assert_eq!(des("Orión"), des("Orion"));
        assert_eq!(des("η Carinae — M\u{a0}51").as_deref(), Some("M 51"));
        assert_eq!(des("η Carinae"), None);
        assert!(designation("ηM51").is_none());
        assert!(designation("M51λ").is_none());
        assert_eq!(designation("🌌 NGC\u{202f}5194"), Some(("NGC", 5194)));
    }

    #[test]
    fn pas_de_faux_positif() {
        // « M5 » ne doit pas être trouvé dans « M51 », ni « M1 » dans « M101 ».
        assert_eq!(des("M5").as_deref(), Some("M 5"));
        assert_eq!(des("M101").as_deref(), Some("M 101"));
        assert!(des("Mon jardin").is_none());
        assert!(des("ASI2600").is_none());
        assert!(des("").is_none());
    }

    #[test]
    fn par_le_nom() {
        assert_eq!(des("Whirlpool").as_deref(), Some("M 51"));
        assert_eq!(des("Galaxie d'Andromede").as_deref(), Some("M 31"));
        assert_eq!(des("nébuleuse de l'Œil de chat").as_deref(), Some("NGC 6543"));
        assert_eq!(des("Little Dumbbell").as_deref(), Some("M 76"));
        assert_eq!(des("Dumbbell").as_deref(), Some("M 27"));
        assert_eq!(des("LMC").as_deref(), Some("Grand Nuage de Magellan"));
    }

    #[test]
    fn nature_et_type() {
        let e = lookup("M1").unwrap();
        assert_eq!(e.nature.label(), "rémanent de supernova");
        assert_eq!(e.nature.kind(), ObjectKind::Nebula);
        assert_eq!(lookup("M13").unwrap().nature.kind(), ObjectKind::Cluster);
        assert_eq!(lookup("M40").unwrap().nature.kind(), ObjectKind::Unknown);
        assert_eq!(lookup("M51").unwrap().other_designation().as_deref(), Some("NGC 5194"));
    }
}
