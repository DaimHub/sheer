//! Conversions inside search: `5 mi in km`, `72 °F`, `5'7" in cm`, `3 h 20 in minutes`. Nothing is asked from anybody for it.
use crate::i18n::Words;
use crate::search::fold;
use crate::{calc, i18n};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Length,
    Area,
    Volume,
    Mass,
    Heat,
    Time,
    Speed,
    Data,
    Flow,
    Pressure,
    Energy,
    Power,
    Fuel,
    Angle,
}
/// How a value becomes one of the unit that all of its kind go by.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    By(f64),
    /// Degrees begin somewhere else.
    From(f64, f64),
    /// Miles for a gallon are the more the less it takes.
    Under(f64),
}
#[derive(Debug)]
struct Unit {
    kind: Kind,
    /// As it is written behind an answer.
    sign: &'static str,
    /// How else it is written, with `|` between them.
    signs: &'static str,
    /// What it is called, folded the way `search` does it. An answer takes the word that was typed.
    words: &'static str,
    turn: Turn,
    /// What it is turned into when nothing else was asked for, and whether it is one of the units of America.
    peer: &'static str,
    american: bool,
}
use Kind::*;
use Turn::*;

const fn unit(kind: Kind, turn: Turn, sign: &'static str, signs: &'static str, words: &'static str) -> Unit {
    Unit { kind, sign, signs, words, turn, peer: "", american: false }
}
impl Unit {
    const fn or(self, peer: &'static str) -> Unit {
        Unit { peer, ..self }
    }
    const fn american(self, peer: &'static str) -> Unit {
        Unit { peer, american: true, ..self }
    }
}

const FOOT: f64 = 0.3048;
const INCH: f64 = 0.0254;
const MILE: f64 = 1609.344;
const POUND: f64 = 0.45359237;
const GALLON: f64 = 3.785411784;
const KIB: f64 = 1024.0;

/// Of two that differ only in capitals the first one is meant when somebody does not care for them.
static UNITS: &[Unit] = &[
    unit(Length, By(1.0), "m", "м", "metre|metres|meter|metern|meters|metro|metros|metri|metr|metry|metrow|metrach|metru|metrech|метр|метра|метров|метрах|メートル|미터|米|公尺").or("ft"),
    unit(Length, By(1e3), "km", "км", "kilometre|kilometres|kilometer|kilometern|kilometers|kilometro|kilometros|quilometro|quilometros|chilometro|chilometri|kilometr|kilometry|kilometrow|kilometrach|kilometru|kilometrech|километр|километра|километров|километрах|キロメートル|킬로미터|公里|千米").or("mi"),
    unit(Length, By(0.1), "dm", "дм", "decimetre|decimetres|dezimeter|decimetro|decimetros"),
    unit(Length, By(0.01), "cm", "см", "centimetre|centimetres|centimeter|centimeters|zentimeter|zentimetern|centimetro|centimetros|centimetri|centymetr|centymetry|centymetrow|centymetrach|centimetr|centimetru|centimetry|centimetrech|santimetre|сантиметр|сантиметра|сантиметров|сантиметрах|センチメートル|センチ|센티미터|厘米|公分").or("in"),
    unit(Length, By(1e-3), "mm", "мм", "millimetre|millimetres|millimeter|millimetern|millimeters|milimetro|milimetros|millimetro|millimetri|milimetr|milimetry|milimetrow|milimetrach|milimetru|milimetrech|milimetre|миллиметр|миллиметра|миллиметров|миллиметрах|ミリメートル|ミリ|밀리미터|毫米|公釐").or("in"),
    unit(Length, By(1e-6), "µm", "μm|um|мкм", "micron|microns|micrometre|micrometres|micrometer|micrometers|mikrometer|микрометр|микрометра|микрометров"),
    unit(Length, By(1e-9), "nm", "нм", "nanometre|nanometres|nanometer|nanometers|nanometern"),
    unit(Length, By(MILE), "mi", "", "mile|miles|mille|milles|meile|meilen|milla|millas|miglio|miglia|milha|milhas|mila|mili|mileach|milach|milich|merfold|миля|мили|миль|милях|dam|マイル|마일|英里|英哩").american("km"),
    unit(Length, By(3.0 * FOOT), "yd", "yds", "yard|yards|verge|verges|yarda|yardas|iarda|iarde|jarda|jardas|jard|jardy|jardow|jardach|yardu|ярд|ярда|ярдов|ярдах|ヤード|야드|码|碼").american("m"),
    unit(Length, By(FOOT), "ft", "'|′|’", "foot|feet|pied|pieds|fus|fuss|pie|pies|piede|piedi|pe|pes|stopa|stopy|stop|stopach|stopu|lab|фут|фута|футов|футах|ayak|フィート|피트|英尺").american("m"),
    unit(Length, By(INCH), "in", "\"|″|”", "po|inch|inches|pouce|pouces|zoll|pulgada|pulgadas|pollice|pollici|polegada|polegadas|cale|cali|calach|palec|palce|palcu|palcich|huvelyk|дюйм|дюйма|дюймов|дюймах|inc|インチ|인치|英寸|英吋").american("cm"),
    unit(Length, By(1852.0), "nmi", "NM", "nautical mile|nautical miles|mille marin|milles marins|mille nautique|milles nautiques|seemeile|seemeilen|milla nautica|millas nauticas|mila morska|mile morskie|морская миля|морские мили|морских миль|海里").american("km"),
    unit(Area, By(1.0), "m²", "m2|m^2|sqm|qm|м²|м2", "square metre|square metres|square meter|square meters|metre carre|metres carres|quadratmeter|quadratmetern|metro cuadrado|metros cuadrados|metro quadro|metri quadrati|metro quadrado|metros quadrados|平方米|平米").or("ft²"),
    unit(Area, By(1e-4), "cm²", "cm2|cm^2|см²|см2", "square centimetre|square centimetres|square centimeter|square centimeters|centimetre carre|centimetres carres|quadratzentimeter|平方厘米").or("in²"),
    unit(Area, By(1e-6), "mm²", "mm2|mm^2|мм²|мм2", ""),
    unit(Area, By(1e6), "km²", "km2|km^2|sqkm|qkm|км²|км2", "square kilometre|square kilometres|square kilometer|square kilometers|kilometre carre|kilometres carres|quadratkilometer|kilometros cuadrados|chilometri quadrati|quilometros quadrados|平方公里").or("mi²"),
    unit(Area, By(1e4), "ha", "га", "hectare|hectares|hektar|hectarea|hectareas|ettaro|ettari|hektary|hektarow|hektaru|гектар|гектара|гектаров|公顷|公頃").or("ac"),
    unit(Area, By(FOOT * FOOT), "ft²", "ft2|ft^2|sq ft|sqft", "square foot|square feet|pied carre|pieds carres|quadratfus|pies cuadrados|piedi quadrati|pes quadrados|平方英尺").american("m²"),
    unit(Area, By(INCH * INCH), "in²", "in2|in^2|sq in|sqin", "square inch|square inches|pouce carre|pouces carres|quadratzoll|平方英寸").american("cm²"),
    unit(Area, By(9.0 * FOOT * FOOT), "yd²", "yd2|yd^2|sq yd|sqyd", "square yard|square yards|verges carrees").american("m²"),
    unit(Area, By(MILE * MILE), "mi²", "mi2|mi^2|sq mi|sqmi", "square mile|square miles|mille carre|milles carres|quadratmeilen|millas cuadradas|miglia quadrate|平方英里").american("km²"),
    unit(Area, By(4046.8564224), "ac", "", "acre|acres|akr|akry|akrow|akru|акр|акра|акров|エーカー|에이커|英亩|英畝").american("ha"),
    unit(Volume, By(1.0), "l", "L|л|ℓ", "litre|litres|liter|litern|liters|litro|litros|litri|litr|litry|litrow|litrach|litru|litrech|литр|литра|литров|литрах|リットル|리터|升|公升").or("gal"),
    unit(Volume, By(0.01), "cl", "cL|сл", "centilitre|centilitres|centiliter|zentiliter|centilitro|centilitros|centilitri").or("fl oz"),
    unit(Volume, By(0.1), "dl", "dL|дл", "decilitre|decilitres|deciliter|deziliter|decilitro|decilitros|decilitri").or("fl oz"),
    unit(Volume, By(1e-3), "ml", "mL|мл", "millilitre|millilitres|milliliter|millilitern|milliliters|mililitro|mililitros|millilitri|mililitr|mililitry|mililitrow|mililitru|миллилитр|миллилитра|миллилитров|ミリリットル|밀리리터|毫升").or("fl oz"),
    unit(Volume, By(1e3), "m³", "m3|m^3|cbm|м³|м3", "cubic metre|cubic metres|cubic meter|cubic meters|metre cube|metres cubes|kubikmeter|metro cubico|metros cubicos|metri cubi|立方米").or("ft³"),
    unit(Volume, By(1e-3), "cm³", "cm3|cm^3|cc|ccm|см³|см3", "cubic centimetre|cubic centimetres|cubic centimeter|cubic centimeters|centimetre cube|centimetres cubes|kubikzentimeter|立方厘米").or("in³"),
    unit(Volume, By(FOOT * FOOT * FOOT * 1e3), "ft³", "ft3|ft^3|cu ft|cuft", "cubic foot|cubic feet|pied cube|pieds cubes|kubikfus").american("m³"),
    unit(Volume, By(INCH * INCH * INCH * 1e3), "in³", "in3|in^3|cu in|cuin", "cubic inch|cubic inches|pouce cube|pouces cubes|kubikzoll").american("cm³"),
    unit(Volume, By(GALLON), "gal", "", "gallon|gallons|gallone|gallonen|galon|galones|galloni|galao|galoes|galony|galonow|galonu|галлон|галлона|галлонов|ガロン|갤런|加仑|加侖").american("l"),
    unit(Volume, By(GALLON / 4.0), "qt", "qts", "quart|quarts").american("l"),
    unit(Volume, By(GALLON / 8.0), "pt", "pts", "pint|pints").american("ml"),
    unit(Volume, By(GALLON / 16.0), "cup", "cups", "").american("ml"),
    unit(Volume, By(GALLON / 128.0), "fl oz", "floz|fl. oz|fl. oz.|oz fl", "fluid ounce|fluid ounces|once liquide|onces liquides").american("ml"),
    unit(Volume, By(GALLON / 256.0), "tbsp", "tbsps|tbs", "tablespoon|tablespoons").american("ml"),
    unit(Volume, By(GALLON / 768.0), "tsp", "tsps", "teaspoon|teaspoons").american("ml"),
    unit(Mass, By(1.0), "kg", "kgs|кг", "kilo|kilos|kilogram|kilograms|kilogramme|kilogrammes|kilogramm|kilogramo|kilogramos|quilo|quilos|quilograma|quilogramas|chilo|chili|chilogrammo|chilogrammi|kilogramy|kilogramow|kilogramach|kilogramu|kilogramech|килограмм|килограмма|килограммов|килограммах|кило|キログラム|킬로그램|公斤|千克").or("lb"),
    unit(Mass, By(1e-3), "g", "gr|г", "gram|grams|gramme|grammes|gramm|gramo|gramos|grama|gramas|grammo|grammi|gramy|gramow|gramach|gramu|gramech|грамм|грамма|граммов|граммах|グラム|그램|克|公克").or("oz"),
    unit(Mass, By(1e-6), "mg", "мг", "milligram|milligrams|milligramme|milligrammes|milligramm|miligramo|miligramos|miligrama|miligramas|milligrammo|milligrammi|miligram|miligramy|miligramow|миллиграмм|миллиграмма|миллиграммов|ミリグラム|밀리그램|毫克"),
    unit(Mass, By(1e-9), "µg", "μg|ug|mcg|мкг", "microgram|micrograms|microgramme|microgrammes|mikrogramm"),
    unit(Mass, By(1e3), "t", "т", "tonne|tonnes|tonnen|tonnellata|tonnellate|tonelada|toneladas|tona|tony|tonach|tuna|tuny|tunach|tonna|тонна|тонны|тонн|тоннах|トン|톤|吨|公噸|噸").or("lb"),
    unit(Mass, By(POUND), "lb", "lbs|lb.|lbs.", "pound|pounds|livre|livres|libra|libras|libbra|libbre|funt|funty|funtow|funtach|liber|librach|libre|font|фунт|фунта|фунтов|фунтах|ポンド|파운드|磅").american("kg"),
    unit(Mass, By(POUND / 16.0), "oz", "oz.", "ounce|ounces|once|onces|unze|unzen|onza|onzas|oncia|onca|oncas|uncja|uncje|uncji|uncjach|unce|unci|uncich|uncia|унция|унции|унций|унциях|ons|オンス|온스|盎司").american("g"),
    unit(Mass, By(POUND * 14.0), "stone", "", "stones").american("kg"),
    unit(Heat, From(1.0, 0.0), "°C", "C|℃|° C|°С", "celsius|degree celsius|degrees celsius|degre celsius|degres celsius|grad celsius|градус цельсия|градуса цельсия|градусов цельсия|цельсия|摄氏度|攝氏度|섭씨").or("°F"),
    unit(Heat, From(5.0 / 9.0, 32.0), "°F", "F|℉|° F", "fahrenheit|degree fahrenheit|degrees fahrenheit|degre fahrenheit|degres fahrenheit|grad fahrenheit|градус фаренгейта|градуса фаренгейта|градусов фаренгейта|фаренгейта|华氏度|華氏度|화씨").american("°C"),
    unit(Heat, From(1.0, 273.15), "K", "", "kelvin|kelvins"),
    unit(Time, By(60.0), "min", "", ""),
    unit(Time, By(3600.0), "h", "", ""),
    unit(Time, By(1.0), "s", "", ""),
    unit(Time, By(1e-3), "ms", "мс", "millisecond|milliseconds|milliseconde|millisecondes|millisekunde|millisekunden|milisegundo|milisegundos|millisecondi|milisekunda|milisekundy|milisekund|миллисекунда|миллисекунды|миллисекунд|毫秒"),
    unit(Time, By(86_400.0), "d", "j", "day|days|jour|jours|tag|tage|tagen|dia|dias|giorno|giorni|dzien|dni|dniach|den|dny|dnech|nap|день|дня|дней|дни|днях|gun|ngay|日|일|天"),
    unit(Time, By(604_800.0), "wk", "wks|sem", "week|weeks|semaine|semaines|woche|wochen|semana|semanas|settimana|settimane|tydzien|tygodnie|tygodni|tygodniach|tyden|tydny|tydnu|tydnech|het|неделя|недели|недель|неделях|hafta|tuan|週間|週|주|周"),
    unit(Speed, By(1.0 / 3.6), "km/h", "kmh|kph|kmph|км/ч", "kilometres per hour|kilometers per hour|kilometres heure|kilometres par heure|kilometre heure|stundenkilometer|kilometros por hora|chilometri orari|quilometros por hora").or("mph"),
    unit(Speed, By(1.0), "m/s", "mps|м/с", "metres per second|meters per second|metres par seconde|meter pro sekunde").or("ft/s"),
    unit(Speed, By(MILE / 3600.0), "mph", "mi/h", "miles per hour|milles a l'heure|meilen pro stunde|millas por hora|miglia orarie|milhas por hora").american("km/h"),
    unit(Speed, By(FOOT), "ft/s", "fps", "feet per second|pieds par seconde").american("m/s"),
    unit(Speed, By(1852.0 / 3600.0), "kn", "kt|kts|nds", "knot|knots|nœud|nœuds|noeud|noeuds|knoten|nudo|nudos|nodo|nodi|узел|узла|узлов|ノット").american("km/h"),
    unit(Data, By(1.0), "B", "o|octet|octets", "byte|bytes|bajt|bajty|bajtow|байт|байта|байтов|字节|位元組"),
    unit(Data, By(1e3), "kB", "KB|Ko|ko|КБ", "kilobyte|kilobytes|kilooctet|kilooctets|килобайт|килобайта"),
    unit(Data, By(1e6), "MB", "Mo|МБ", "megabyte|megabytes|megaoctet|megaoctets|мегабайт|мегабайта"),
    unit(Data, By(1e9), "GB", "Go|ГБ", "gigabyte|gigabytes|gigaoctet|gigaoctets|гигабайт|гигабайта"),
    unit(Data, By(1e12), "TB", "To|ТБ", "terabyte|terabytes|teraoctet|teraoctets|терабайт|терабайта"),
    unit(Data, By(1e15), "PB", "Po|ПБ", "petabyte|petabytes|petaoctet|petaoctets"),
    unit(Data, By(KIB), "KiB", "Kio", "kibibyte|kibibytes"),
    unit(Data, By(KIB * KIB), "MiB", "Mio", "mebibyte|mebibytes"),
    unit(Data, By(KIB * KIB * KIB), "GiB", "Gio", "gibibyte|gibibytes"),
    unit(Data, By(KIB * KIB * KIB * KIB), "TiB", "Tio", "tebibyte|tebibytes"),
    unit(Data, By(0.125), "bit", "bits|бит", ""),
    unit(Data, By(125.0), "kbit", "kbits|Kb", "kilobit|kilobits"),
    unit(Data, By(125e3), "Mbit", "Mbits|Mb", "megabit|megabits"),
    unit(Data, By(125e6), "Gbit", "Gbits|Gb", "gigabit|gigabits"),
    unit(Flow, By(125.0), "kbit/s", "kb/s|Kb/s|kbps|kbits/s", ""),
    unit(Flow, By(125e3), "Mbit/s", "Mb/s|Mbps|Mbits/s|мбит/с", ""),
    unit(Flow, By(125e6), "Gbit/s", "Gb/s|Gbps|Gbits/s|гбит/с", ""),
    unit(Flow, By(1e3), "kB/s", "KB/s|Ko/s|ko/s|КБ/с", ""),
    unit(Flow, By(1e6), "MB/s", "Mo/s|МБ/с", ""),
    unit(Flow, By(1e9), "GB/s", "Go/s|ГБ/с", ""),
    unit(Pressure, By(1.0), "bar", "bars", "бар").or("psi"),
    unit(Pressure, By(1e-3), "mbar", "мбар", "millibar|millibars").or("psi"),
    unit(Pressure, By(1e-3), "hPa", "гПа", "hectopascal|hectopascals|hektopascal").or("psi"),
    unit(Pressure, By(0.01), "kPa", "кПа", "kilopascal|kilopascals").or("psi"),
    unit(Pressure, By(1e-5), "Pa", "Па", "pascal|pascals"),
    unit(Pressure, By(0.0689475729317831), "psi", "", "").american("bar"),
    unit(Pressure, By(1.01325), "atm", "", "atmosphere|atmospheres|atmosphare|атмосфера|атмосферы"),
    unit(Energy, By(1.0), "J", "Дж", "joule|joules"),
    unit(Energy, By(1e3), "kJ", "кДж", "kilojoule|kilojoules"),
    unit(Energy, By(4184.0), "kcal", "ккал", "kilocalorie|kilocalories|kilokalorie|kilokalorien|kilocaloria|kilocalorias|килокалория|килокалории|килокалорий"),
    unit(Energy, By(3600.0), "Wh", "Вт·ч", "wattheure|wattheures|wattstunde|wattstunden"),
    unit(Energy, By(3.6e6), "kWh", "кВт·ч|кВтч", "kilowattheure|kilowattheures|kilowattstunde|kilowattstunden|kilowatt hour|kilowatt hours"),
    unit(Energy, By(3.6e9), "MWh", "МВт·ч", "megawattheure|megawattheures|megawattstunde|megawattstunden"),
    unit(Energy, By(3.6e12), "GWh", "ГВт·ч", "gigawattheure|gigawattheures|gigawattstunde|gigawattstunden"),
    unit(Power, By(1.0), "W", "Вт", "watt|watts|ватт"),
    unit(Power, By(1e3), "kW", "кВт", "kilowatt|kilowatts|киловатт"),
    unit(Power, By(1e6), "MW", "МВт", "megawatt|megawatts|мегаватт"),
    unit(Power, By(735.49875), "ch", "PS|cv|л.с.", "cheval|chevaux|pferdestarke|pferdestarken|caballos|cavalli|cavalos"),
    unit(Power, By(745.6998715822702), "hp", "", "horsepower"),
    unit(Fuel, By(1.0), "l/100 km", "l/100km|L/100km|L/100 km|l/100|л/100 км|л/100км", "litres aux 100|litres aux cent").or("mpg"),
    unit(Fuel, Under(GALLON * 1e5 / MILE), "mpg", "", "miles per gallon|milles au gallon").american("l/100 km"),
    unit(Angle, By(1.0), "°", "deg", "degree|degrees|degre|degres|grad|grado|grados|gradi|grau|graus|stopien|stopnie|stopni|градус|градуса|градусов"),
    unit(Angle, By(180.0 / std::f64::consts::PI), "rad", "рад", "radian|radians|radiant|radianti|radianes|radianos"),
];

/// Words between the two units, of all languages. Many leave them out.
const INTO: &[&str] = &[
    "in",
    "to",
    "into",
    "as",
    "en",
    "vers",
    "nach",
    "a",
    "em",
    "para",
    "na",
    "do",
    "v",
    "w",
    "i",
    "til",
    "till",
    "naar",
    "u",
    "uz",
    "į",
    "în",
    "ke",
    "σε",
    "в",
    "на",
    "у",
    "إلى",
    "الى",
    "به",
    "เป็น",
    "kac",
    "kaç",
    "sang",
    "を",
    "は",
    "到",
    "是",
    "等于",
    "等於",
    "=",
    "->",
    "=>",
    "→",
];

/// What was typed as a conversion, and what it comes to.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// `8.04672 km`, or `3h 20m`.
    pub shown: String,
    /// The same as a bare number.
    pub number: String,
}

/// A unit at the beginning of a text: how many bytes that takes, whether its name was a word, and whether the capitals are the same as well.
#[derive(Clone, Copy)]
struct Seen {
    unit: &'static Unit,
    len: usize,
    word: bool,
    exact: bool,
}

/// `comma` as in `calc`. `american`: a length without a second unit is wanted in feet and miles, for others it is the other way round.
pub fn read(text: &str, comma: bool, points: bool, american: bool) -> Option<Answer> {
    let text = text.trim().trim_start_matches('=').trim_start().trim_end_matches(['?', '？', ' ', 'に']);
    // It begins with a number, and nobody types a long one.
    if !text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '(' | '.' | ',')) || text.chars().nth(80).is_some() {
        return None;
    }
    let words = i18n::words();
    let (value, from, rest) = source(text, comma, points, &words)?;
    let to = match target(rest.trim_start(), &words) {
        Target::Is(to) => to,
        // Not said, or not typed to its end.
        Target::Open => {
            let peer = named(from.peer).filter(|_| from.american != american)?;
            Seen { unit: peer, len: 0, word: false, exact: false }
        }
        Target::Other => return None,
    };
    if to.unit.kind != from.kind {
        return None;
    }
    let base = from.turn.into_base(value);
    let is = to.unit.turn.out_of_base(base);
    // Nothing is colder, and no car needs less than nothing.
    if !is.is_finite() || from.kind == Heat && base < -273.15 - 1e-9 || from.kind == Fuel && base <= 0.0 {
        return None;
    }
    let is = if from.kind == Heat { (is * 100.0).round() / 100.0 } else { round(is) };
    let number = calc::show(is, comma);
    if number == "0" && base != 0.0 && from.kind != Heat {
        return None;
    }
    let clock = if from.kind == Time && is > 1.0 && is != is.trunc() && to.unit.sign != "wk" { clock(base) } else { None };
    // A French computer counts in Go, and a week is not a "wk" for everybody.
    let typed = &rest[rest.len() - to.len..];
    let sign = match from.kind {
        Heat => to.unit.sign.into(),
        _ if to.word => typed.to_lowercase(),
        Time | Data | Flow if to.exact => typed.into(),
        _ => to.unit.sign.to_string(),
    };
    let gap = if sign == "°" { "" } else { " " };
    Some(Answer { shown: clock.unwrap_or_else(|| format!("{number}{gap}{sign}")), number })
}

/// `3h 20m` says more than 3.33333 hours. Only where nothing is left out by it.
fn clock(secs: f64) -> Option<String> {
    let whole = secs.round();
    let least = if whole < 3600.0 {
        1.0
    } else if whole < 86_400.0 {
        60.0
    } else {
        3600.0
    };
    (whole % least == 0.0 && whole > 60.0 && (secs - whole).abs() < 1e-6 && whole < 1e9).then(|| i18n::exact(whole as i64))
}

impl Turn {
    fn into_base(self, v: f64) -> f64 {
        match self {
            By(one) => v * one,
            From(one, zero) => (v - zero) * one,
            Under(k) => k / v,
        }
    }
    fn out_of_base(self, v: f64) -> f64 {
        match self {
            By(one) => v / one,
            From(one, zero) => v / one + zero,
            Under(k) => k / v,
        }
    }
}

/// Six digits that count, and never fewer than stand before the point.
fn round(v: f64) -> f64 {
    if v == 0.0 {
        return 0.0;
    }
    let digits = (5 - v.abs().log10().floor() as i32).max(0);
    format!("{v:.*}", digits.min(20) as usize).parse().unwrap_or(v)
}

/// What is to be converted: its value, its unit, and what stands behind it. `5 ft 7 in` and `3h20` are one length and one time.
fn source<'a>(text: &'a str, comma: bool, points: bool, words: &[&'static Words]) -> Option<(f64, &'static Unit, &'a str)> {
    let mut before = ' ';
    let mut found = None;
    for (i, c) in text.char_indices() {
        // A unit begins where no word goes on.
        if i > 0 && !before.is_alphabetic() && !c.is_ascii_digit() && !c.is_whitespace() {
            if let Some(seen) = at_start(&text[i..], words) {
                if let Some(v) = calc::value(&text[..i], comma, points) {
                    found = Some((v, seen, i + seen.len));
                    break;
                }
            }
        }
        before = c;
    }
    let (first, seen, end) = found?;
    let mut rest = &text[end..];
    let (unit, mut last) = (seen.unit, seen.unit);
    let By(one) = unit.turn else { return Some((first, unit, rest)) };
    let mut more = 0.0;
    loop {
        let on = rest.trim_start();
        let digits = on.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ',')).unwrap_or(on.len());
        if !on.starts_with(|c: char| c.is_ascii_digit()) {
            break;
        }
        let v = calc::value(&on[..digits], comma, points)?;
        let behind = on[digits..].trim_start();
        let next = at_start(behind, words).filter(|s| s.unit.kind == unit.kind);
        // Without a unit of its own it is the next smaller one: `3h20`, `5'7`.
        let smaller = next.map_or_else(|| below(last), |s| Some(s.unit))?;
        let (By(this), By(that)) = (smaller.turn, last.turn) else { return None };
        if this >= that {
            return None;
        }
        more += v * this;
        rest = next.map_or(behind, |s| &behind[s.len..]);
        last = smaller;
        if next.is_none() {
            break;
        }
    }
    Some((first + more / one * if first < 0.0 { -1.0 } else { 1.0 }, unit, rest))
}
fn below(unit: &Unit) -> Option<&'static Unit> {
    named(match unit.sign {
        "h" => "min",
        "min" => "s",
        "ft" => "in",
        "lb" => "oz",
        _ => return None,
    })
}

enum Target {
    Is(Seen),
    /// None is there, or only the beginning of one.
    Open,
    Other,
}
fn target(rest: &str, words: &[&'static Words]) -> Target {
    let whole = |t: &str| at_start(t, words).filter(|s| s.len == t.len());
    // Followed by something else than the rest of a longer word. "To" is a terabyte in French, "to" stands between.
    let between =
        |t: &str| INTO.iter().filter(|w| t.strip_prefix(**w).is_some_and(|r| w.ends_with(|c: char| !c.is_alphabetic() || wide(c)) || !r.starts_with(char::is_alphanumeric))).map(|w| w.len()).max();
    let mut t = rest.trim_end();
    if between(t) == Some(t.len()) {
        // "5 ft in" is on its way to "5 ft in cm".
        return Target::Open;
    }
    while let Some(len) = between(t).filter(|_| whole(t).is_none()) {
        t = t[len..].trim_start_matches([' ', '?', ':']);
    }
    match whole(t) {
        Some(s) => Target::Is(s),
        None if begins(t, words) => Target::Open,
        None => Target::Other,
    }
}

/// The unit a text begins with, the longest one that fits.
fn at_start(text: &str, words: &[&'static Words]) -> Option<Seen> {
    let mut best: Option<Seen> = None;
    names(text.chars().next()?, words, |n| {
        let Some((len, exact)) = fits(text, n.name) else { return };
        // Capitals decide only between two that are written with the same letters.
        if best.is_none_or(|b| len > b.len || len == b.len && exact && !b.exact) {
            best = Some(Seen { unit: n.unit, len, word: n.word, exact });
        }
    });
    best
}
/// Whether there is a unit whose name goes on from here.
fn begins(text: &str, words: &[&'static Words]) -> bool {
    let (mut any, Some(first)) = (false, text.chars().next()) else { return true };
    names(first, words, |n| {
        let mut name = n.name.chars();
        any |= text.chars().all(|c| name.next().is_some_and(|n| fold(n) == fold(c)));
    });
    any
}

#[derive(Clone, Copy)]
struct Named {
    unit: &'static Unit,
    name: &'static str,
    word: bool,
}
/// All names that begin with a letter. Hours, minutes and seconds are called what reminders call them.
fn names(first: char, words: &[&'static Words], mut each: impl FnMut(Named)) {
    static BY_LETTER: LazyLock<HashMap<char, Vec<Named>>> = LazyLock::new(|| {
        let mut all: HashMap<char, Vec<Named>> = HashMap::new();
        for unit in UNITS {
            let list = |names: &'static str, word| names.split('|').filter(|n| !n.is_empty()).map(move |name| Named { unit, name, word });
            for n in list(unit.sign, false).chain(list(unit.signs, false)).chain(list(unit.words, true)) {
                all.entry(n.name.chars().next().map_or(' ', fold)).or_default().push(n);
            }
        }
        all
    });
    let first = fold(first);
    BY_LETTER.get(&first).into_iter().flatten().for_each(|n| each(*n));
    for w in words {
        for (sign, all) in [("h", &w.hours), ("min", &w.minutes), ("s", &w.seconds)] {
            for name in all.iter().filter(|n| n.chars().next().map(fold) == Some(first)) {
                if let Some(unit) = named(sign) {
                    each(Named { unit, name, word: name.chars().count() > 3 });
                }
            }
        }
    }
}
/// The one with this sign.
fn named(sign: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.sign == sign)
}
/// How many bytes of the text the name takes, and whether its capitals are the same as well.
fn fits(text: &str, name: &str) -> Option<(usize, bool)> {
    let (mut t, mut exact, mut last) = (text.char_indices(), true, ' ');
    for n in name.chars() {
        let c = t.next()?.1;
        if c != n && fold(c) != fold(n) {
            return None;
        }
        exact &= c == n;
        last = n;
    }
    let (len, next) = t.next().unwrap_or((text.len(), ' '));
    let over = match next {
        _ if wide(last) => true,
        c if last.is_ascii_digit() => !c.is_alphanumeric(),
        c if last.is_alphabetic() => !c.is_alphabetic() && !matches!(c, '²' | '³' | '^'),
        _ => true,
    };
    over.then_some((len, exact))
}
/// Letters of languages that leave no space between words.
fn wide(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn shown(text: &str) -> String {
        read(text, false, false, false).map(|a| a.shown).unwrap_or_default()
    }
    #[test]
    fn as_people_type_it() {
        for (typed, is) in [
            ("5 mi in km", "8.04672 km"),
            ("5 mi en km", "8.04672 km"),
            ("5mi km", "8.04672 km"),
            ("5 miles to kilometres", "8.04672 kilometres"),
            ("1 mile en kilomètres", "1.60934 kilomètres"),
            ("10 km = ? mi", "6.21371 mi"),
            ("=10 KM -> MI", "6.21371 mi"),
            ("5'7\" in cm", "170.18 cm"),
            ("5'7 in cm", "170.18 cm"),
            ("5 ft 7 in in cm", "170.18 cm"),
            ("5 ft 7 in cm", "170.18 cm"),
            ("5 ft in in", "60 in"),
            ("6 pieds en m", "1.8288 m"),
            ("27 pouces en cm", "68.58 cm"),
            ("27 po en cm", "68.58 cm"),
            ("1/2 in in mm", "12.7 mm"),
            ("5 x 3 m in ft", "49.2126 ft"),
            ("10 000 m en km", "10 km"),
            ("180 lb in kg", "81.6466 kg"),
            ("180 livres en kg", "81.6466 kg"),
            ("2 lb 3 oz in g", "992.233 g"),
            ("72 °F en °C", "22.22 °C"),
            ("72f in c", "22.22 °C"),
            ("72 ° F to celsius", "22.22 °C"),
            ("-40 c in f", "-40 °F"),
            ("0 °C in K", "273.15 K"),
            ("100 km/h in mph", "62.1371 mph"),
            ("100 kmh en m/s", "27.7778 m/s"),
            ("30 mpg in l/100km", "7.84049 l/100 km"),
            ("6 l/100 km en mpg", "39.2024 mpg"),
            ("2 cups in ml", "473.176 ml"),
            ("12 fl oz in cl", "35.4882 cl"),
            ("50 m2 en ft2", "538.196 ft²"),
            ("1 acre in m²", "4046.86 m²"),
            ("3 h 20 in minutes", "200 minutes"),
            ("3h20 en min", "200 min"),
            ("1 h 30 min 30 s in s", "5430 s"),
            ("200 min in h", "3h 20m"),
            ("90 s in min", "1m 30s"),
            ("30 min in h", "0.5 h"),
            ("100 hours in days", "4d 4h"),
            ("100000 s in days", "1.15741 days"),
            ("21 days in weeks", "3 weeks"),
            ("100 days in weeks", "14.2857 weeks"),
            ("500 Go en To", "0.5 To"),
            ("500 go en to", "0.5 TB"),
            ("1 TB in GiB", "931.323 GiB"),
            ("100 Mbps in MB/s", "12.5 MB/s"),
            ("100 mb/s en mo/s", "12.5 MB/s"),
            ("35 psi in bar", "2.41317 bar"),
            ("500 kcal in kJ", "2092 kJ"),
            ("2 MWh en kWh", "2000 kWh"),
            ("150 ch en kW", "110.325 kW"),
            ("180° in rad", "3.14159 rad"),
            ("5 миль в км", "8.04672 km"),
            ("5マイルをkmに", "8.04672 km"),
            ("5マイルをkm", "8.04672 km"),
            ("1 mm in km", "0.000001 km"),
            ("1 km in mm", "1000000 mm"),
            ("1609344 mm in m", "1609.34 m"),
            ("5e3 m in km", "5 km"),
        ] {
            assert_eq!(shown(typed), is, "{typed}");
        }
        let comma = |t: &str| read(t, true, true, false).map(|a| (a.shown, a.number)).unwrap_or_default();
        assert_eq!(comma("1,5 km en m"), ("1500 m".into(), "1500".into()));
        assert_eq!(comma("5 mi en km"), ("8,04672 km".into(), "8,04672".into()));
        assert_eq!(comma("200 min en h"), ("3h 20m".into(), "3,33333".into()));
    }
    /// What the settings show as an example can be typed like that.
    #[test]
    fn the_examples_of_every_language_are_right() {
        for l in crate::i18n::locales() {
            let text = l.text("“5 mi in km” or “72 °F”, worked out on this PC");
            let said: Vec<_> = text.split(['“', '”', '„', '«', '»', '「', '」']).collect();
            assert_eq!([said[1], said[3]].map(shown), ["8.04672 km", "22.22 °C"], "{}: {text}", l.code);
        }
    }
    #[test]
    fn without_a_second_unit_it_is_the_other_way_of_measuring() {
        let both = |t: &str| [false, true].map(|american| read(t, false, false, american).map(|a| a.shown).unwrap_or_default());
        for (typed, metric, american) in [
            ("5 mi", "8.04672 km", ""),
            ("5 km", "", "3.10686 mi"),
            ("72f", "22.22 °C", ""),
            ("20 °C", "", "68 °F"),
            ("180 lbs", "81.6466 kg", ""),
            ("80 kg", "", "176.37 lb"),
            ("6'2", "1.8796 m", ""),
            ("5 ft in", "1.524 m", ""),
            ("5 mi i", "8.04672 km", ""),
            ("3 h 20", "", ""),
            ("500 go to", "", ""),
        ] {
            assert_eq!(both(typed), [metric, american], "{typed}");
        }
        for u in UNITS.iter().filter(|u| !u.peer.is_empty()) {
            let peer = named(u.peer).unwrap_or_else(|| panic!("{} turns into nothing", u.sign));
            assert!(peer.kind == u.kind && peer.american != u.american, "{} and {}", u.sign, peer.sign);
        }
    }
    #[test]
    fn what_is_something_else() {
        for typed in [
            "",
            "5",
            "5 5",
            "mi",
            "km in mi",
            "5 mi in kg",
            "365",
            "3d",
            "7zip",
            "5 pm",
            "21st",
            "1st",
            "2nd",
            "4k",
            "4k video",
            "7 in 1",
            "5 min",
            "10 km run",
            "5 miles away",
            "5 mi in kmz",
            "c++",
            "5 c#",
            "2026",
            "28/12",
            "5 apples in kg",
            "-300 °C in F",
            "0 mpg in l/100km",
            "-5 mpg in l/100km",
            "1/0 m in km",
            "5 m in",
            "+33 6 12 34 56 78",
            "10 in 5",
            "10 km 5 mi",
            "192.168.1.1",
            "5 m² in m",
        ] {
            assert_eq!(shown(typed), "", "{typed}");
        }
    }
    #[test]
    fn no_name_stands_for_two() {
        let mut signs: HashMap<&str, &str> = HashMap::new();
        for u in UNITS {
            for n in std::iter::once(u.sign).chain(u.signs.split('|')).chain(u.words.split('|')).filter(|n| !n.is_empty()) {
                let was = signs.insert(n, u.sign);
                assert!(was.is_none(), "{n} is {} and {}", was.unwrap_or(""), u.sign);
            }
            let folded = |n: &str| n.chars().map(fold).collect::<String>() == n;
            assert!(u.words.split('|').all(folded), "the words for {} have to be folded", u.sign);
        }
        // What differs only in capitals has to be named in the test above it, so that nobody adds one unseen.
        let mut same: HashMap<String, Vec<&str>> = HashMap::new();
        for (n, sign) in &signs {
            let all = same.entry(n.chars().map(fold).collect()).or_default();
            if !all.contains(sign) {
                all.push(sign);
            }
        }
        let mut twice: Vec<String> = same.into_iter().filter(|(_, all)| all.len() > 1).map(|(n, _)| n).collect();
        twice.sort();
        assert_eq!(twice, ["gb", "gb/s", "j", "kb", "kb/s", "mb", "mb/s", "nm", "po"]);
    }
    /// Every unit into every other of its kind and back again, by all of their names.
    #[test]
    fn there_and_back() {
        let mut n = 7u64;
        for a in UNITS {
            for b in UNITS.iter().filter(|b| b.kind == a.kind) {
                n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let v = 1.0 + (n >> 40) as f64 / 1000.0;
                let (over, back) = (b.turn.out_of_base(a.turn.into_base(v)), |x: f64| a.turn.out_of_base(b.turn.into_base(x)));
                assert!((back(over) - v).abs() < v.abs() * 1e-9 + 1e-9, "{v} {} in {}", a.sign, b.sign);
                let names = |u: &'static Unit| std::iter::once(u.sign).chain(u.signs.split('|')).chain(u.words.split('|')).filter(|n| !n.is_empty());
                let first = read(&format!("12 {} in {}", a.sign, b.sign), false, false, false);
                for (x, y) in names(a).map(|x| (x, b.sign)).chain(names(b).map(|y| (a.sign, y))) {
                    let again = read(&format!("12 {x} in {y}"), false, false, false);
                    assert_eq!(again.map(|a| a.number), first.clone().map(|a| a.number), "{x} in {y}");
                }
            }
        }
    }
    #[test]
    fn six_digits_that_count() {
        for (v, is) in
            [(8.04672, "8.04672"), (1609344.4, "1609344"), (0.0006213711922, "0.000621371"), (-22.222222, "-22.2222"), (999999.7, "1000000"), (99999.96, "100000"), (1.0 / 3.0, "0.333333"), (0.0, "0")]
        {
            assert_eq!(calc::show(round(v), false), is, "{v}");
        }
    }
}
