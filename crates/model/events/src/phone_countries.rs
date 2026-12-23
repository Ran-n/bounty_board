/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:18:57.357158
+ Revised: 	2026/12/15 15:18:57.357158
*/

//! The countries a phone number can belong to, with their dialling codes, and the country an address names.
//!
//! Generated from libphonenumber's supported regions (dialling codes) and flagcdn.com's country names; regions
//! without a flag (Ascension, Tristan da Cunha) are left out. Several countries share a code (+1, +44, +7), which
//! is why players store the country, not the code. The table is the Python app's, checked by a golden.

use bounty_board_core::text::{casefold, is_digit, strip};
use std::collections::HashMap;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

/// A country with its dialling code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhoneCountry {
    /// ISO 3166-1 alpha-2, upper case.
    pub code: &'static str,
    pub name: &'static str,
    pub dial: u32,
}

impl PhoneCountry {
    /// The dialling code as written: `+34`.
    pub fn dial_code(&self) -> String {
        format!("+{}", self.dial)
    }
}

pub(crate) const fn country(code: &'static str, name: &'static str, dial: u32) -> PhoneCountry {
    PhoneCountry { code, name, dial }
}

/// Every country, by name.
pub const PHONE_COUNTRIES: [PhoneCountry; 243] = [
    country("AF", "Afghanistan", 93),
    country("AL", "Albania", 355),
    country("DZ", "Algeria", 213),
    country("AS", "American Samoa", 1),
    country("AD", "Andorra", 376),
    country("AO", "Angola", 244),
    country("AI", "Anguilla", 1),
    country("AG", "Antigua and Barbuda", 1),
    country("AR", "Argentina", 54),
    country("AM", "Armenia", 374),
    country("AW", "Aruba", 297),
    country("AU", "Australia", 61),
    country("AT", "Austria", 43),
    country("AZ", "Azerbaijan", 994),
    country("BS", "Bahamas", 1),
    country("BH", "Bahrain", 973),
    country("BD", "Bangladesh", 880),
    country("BB", "Barbados", 1),
    country("BY", "Belarus", 375),
    country("BE", "Belgium", 32),
    country("BZ", "Belize", 501),
    country("BJ", "Benin", 229),
    country("BM", "Bermuda", 1),
    country("BT", "Bhutan", 975),
    country("BO", "Bolivia", 591),
    country("BA", "Bosnia and Herzegovina", 387),
    country("BW", "Botswana", 267),
    country("BR", "Brazil", 55),
    country("IO", "British Indian Ocean Territory", 246),
    country("VG", "British Virgin Islands", 1),
    country("BN", "Brunei", 673),
    country("BG", "Bulgaria", 359),
    country("BF", "Burkina Faso", 226),
    country("BI", "Burundi", 257),
    country("KH", "Cambodia", 855),
    country("CM", "Cameroon", 237),
    country("CA", "Canada", 1),
    country("CV", "Cape Verde", 238),
    country("BQ", "Caribbean Netherlands", 599),
    country("KY", "Cayman Islands", 1),
    country("CF", "Central African Republic", 236),
    country("TD", "Chad", 235),
    country("CL", "Chile", 56),
    country("CN", "China", 86),
    country("CX", "Christmas Island", 61),
    country("CC", "Cocos (Keeling) Islands", 61),
    country("CO", "Colombia", 57),
    country("KM", "Comoros", 269),
    country("CK", "Cook Islands", 682),
    country("CR", "Costa Rica", 506),
    country("HR", "Croatia", 385),
    country("CU", "Cuba", 53),
    country("CW", "Curaçao", 599),
    country("CY", "Cyprus", 357),
    country("CZ", "Czechia", 420),
    country("CI", "Côte d'Ivoire (Ivory Coast)", 225),
    country("CD", "DR Congo", 243),
    country("DK", "Denmark", 45),
    country("DJ", "Djibouti", 253),
    country("DM", "Dominica", 1),
    country("DO", "Dominican Republic", 1),
    country("EC", "Ecuador", 593),
    country("EG", "Egypt", 20),
    country("SV", "El Salvador", 503),
    country("GQ", "Equatorial Guinea", 240),
    country("ER", "Eritrea", 291),
    country("EE", "Estonia", 372),
    country("SZ", "Eswatini (Swaziland)", 268),
    country("ET", "Ethiopia", 251),
    country("FK", "Falkland Islands", 500),
    country("FO", "Faroe Islands", 298),
    country("FJ", "Fiji", 679),
    country("FI", "Finland", 358),
    country("FR", "France", 33),
    country("GF", "French Guiana", 594),
    country("PF", "French Polynesia", 689),
    country("GA", "Gabon", 241),
    country("GM", "Gambia", 220),
    country("GE", "Georgia", 995),
    country("DE", "Germany", 49),
    country("GH", "Ghana", 233),
    country("GI", "Gibraltar", 350),
    country("GR", "Greece", 30),
    country("GL", "Greenland", 299),
    country("GD", "Grenada", 1),
    country("GP", "Guadeloupe", 590),
    country("GU", "Guam", 1),
    country("GT", "Guatemala", 502),
    country("GG", "Guernsey", 44),
    country("GN", "Guinea", 224),
    country("GW", "Guinea-Bissau", 245),
    country("GY", "Guyana", 592),
    country("HT", "Haiti", 509),
    country("HN", "Honduras", 504),
    country("HK", "Hong Kong", 852),
    country("HU", "Hungary", 36),
    country("IS", "Iceland", 354),
    country("IN", "India", 91),
    country("ID", "Indonesia", 62),
    country("IR", "Iran", 98),
    country("IQ", "Iraq", 964),
    country("IE", "Ireland", 353),
    country("IM", "Isle of Man", 44),
    country("IL", "Israel", 972),
    country("IT", "Italy", 39),
    country("JM", "Jamaica", 1),
    country("JP", "Japan", 81),
    country("JE", "Jersey", 44),
    country("JO", "Jordan", 962),
    country("KZ", "Kazakhstan", 7),
    country("KE", "Kenya", 254),
    country("KI", "Kiribati", 686),
    country("XK", "Kosovo", 383),
    country("KW", "Kuwait", 965),
    country("KG", "Kyrgyzstan", 996),
    country("LA", "Laos", 856),
    country("LV", "Latvia", 371),
    country("LB", "Lebanon", 961),
    country("LS", "Lesotho", 266),
    country("LR", "Liberia", 231),
    country("LY", "Libya", 218),
    country("LI", "Liechtenstein", 423),
    country("LT", "Lithuania", 370),
    country("LU", "Luxembourg", 352),
    country("MO", "Macau", 853),
    country("MG", "Madagascar", 261),
    country("MW", "Malawi", 265),
    country("MY", "Malaysia", 60),
    country("MV", "Maldives", 960),
    country("ML", "Mali", 223),
    country("MT", "Malta", 356),
    country("MH", "Marshall Islands", 692),
    country("MQ", "Martinique", 596),
    country("MR", "Mauritania", 222),
    country("MU", "Mauritius", 230),
    country("YT", "Mayotte", 262),
    country("MX", "Mexico", 52),
    country("FM", "Micronesia", 691),
    country("MD", "Moldova", 373),
    country("MC", "Monaco", 377),
    country("MN", "Mongolia", 976),
    country("ME", "Montenegro", 382),
    country("MS", "Montserrat", 1),
    country("MA", "Morocco", 212),
    country("MZ", "Mozambique", 258),
    country("MM", "Myanmar", 95),
    country("NA", "Namibia", 264),
    country("NR", "Nauru", 674),
    country("NP", "Nepal", 977),
    country("NL", "Netherlands", 31),
    country("NC", "New Caledonia", 687),
    country("NZ", "New Zealand", 64),
    country("NI", "Nicaragua", 505),
    country("NE", "Niger", 227),
    country("NG", "Nigeria", 234),
    country("NU", "Niue", 683),
    country("NF", "Norfolk Island", 672),
    country("KP", "North Korea", 850),
    country("MK", "North Macedonia", 389),
    country("MP", "Northern Mariana Islands", 1),
    country("NO", "Norway", 47),
    country("OM", "Oman", 968),
    country("PK", "Pakistan", 92),
    country("PW", "Palau", 680),
    country("PS", "Palestine", 970),
    country("PA", "Panama", 507),
    country("PG", "Papua New Guinea", 675),
    country("PY", "Paraguay", 595),
    country("PE", "Peru", 51),
    country("PH", "Philippines", 63),
    country("PL", "Poland", 48),
    country("PT", "Portugal", 351),
    country("PR", "Puerto Rico", 1),
    country("QA", "Qatar", 974),
    country("CG", "Republic of the Congo", 242),
    country("RO", "Romania", 40),
    country("RU", "Russia", 7),
    country("RW", "Rwanda", 250),
    country("RE", "Réunion", 262),
    country("BL", "Saint Barthélemy", 590),
    country("SH", "Saint Helena, Ascension and Tristan da Cunha", 290),
    country("KN", "Saint Kitts and Nevis", 1),
    country("LC", "Saint Lucia", 1),
    country("MF", "Saint Martin", 590),
    country("PM", "Saint Pierre and Miquelon", 508),
    country("VC", "Saint Vincent and the Grenadines", 1),
    country("WS", "Samoa", 685),
    country("SM", "San Marino", 378),
    country("SA", "Saudi Arabia", 966),
    country("SN", "Senegal", 221),
    country("RS", "Serbia", 381),
    country("SC", "Seychelles", 248),
    country("SL", "Sierra Leone", 232),
    country("SG", "Singapore", 65),
    country("SX", "Sint Maarten", 1),
    country("SK", "Slovakia", 421),
    country("SI", "Slovenia", 386),
    country("SB", "Solomon Islands", 677),
    country("SO", "Somalia", 252),
    country("ZA", "South Africa", 27),
    country("KR", "South Korea", 82),
    country("SS", "South Sudan", 211),
    country("ES", "Spain", 34),
    country("LK", "Sri Lanka", 94),
    country("SD", "Sudan", 249),
    country("SR", "Suriname", 597),
    country("SJ", "Svalbard and Jan Mayen", 47),
    country("SE", "Sweden", 46),
    country("CH", "Switzerland", 41),
    country("SY", "Syria", 963),
    country("ST", "São Tomé and Príncipe", 239),
    country("TW", "Taiwan", 886),
    country("TJ", "Tajikistan", 992),
    country("TZ", "Tanzania", 255),
    country("TH", "Thailand", 66),
    country("TL", "Timor-Leste", 670),
    country("TG", "Togo", 228),
    country("TK", "Tokelau", 690),
    country("TO", "Tonga", 676),
    country("TT", "Trinidad and Tobago", 1),
    country("TN", "Tunisia", 216),
    country("TR", "Turkey", 90),
    country("TM", "Turkmenistan", 993),
    country("TC", "Turks and Caicos Islands", 1),
    country("TV", "Tuvalu", 688),
    country("UG", "Uganda", 256),
    country("UA", "Ukraine", 380),
    country("AE", "United Arab Emirates", 971),
    country("GB", "United Kingdom", 44),
    country("US", "United States", 1),
    country("VI", "United States Virgin Islands", 1),
    country("UY", "Uruguay", 598),
    country("UZ", "Uzbekistan", 998),
    country("VU", "Vanuatu", 678),
    country("VA", "Vatican City (Holy See)", 39),
    country("VE", "Venezuela", 58),
    country("VN", "Vietnam", 84),
    country("WF", "Wallis and Futuna", 681),
    country("EH", "Western Sahara", 212),
    country("YE", "Yemen", 967),
    country("ZM", "Zambia", 260),
    country("ZW", "Zimbabwe", 263),
    country("AX", "Åland Islands", 358),
];

/// Country spellings venue addresses use that aren't the listed names; keys are in [`plain`] form. The one table
/// every address reader shares ([`country_in_address`], `world_regions::region_of`).
pub const COUNTRY_ALIASES: [(&str, &str); 32] = [
    ("usa", "US"),
    ("u.s.a", "US"),
    ("us", "US"),
    ("u.s", "US"),
    ("united states of america", "US"),
    ("uk", "GB"),
    ("u.k", "GB"),
    ("great britain", "GB"),
    ("england", "GB"),
    ("scotland", "GB"),
    ("wales", "GB"),
    ("northern ireland", "GB"),
    ("uae", "AE"),
    ("czech republic", "CZ"),
    ("holland", "NL"),
    ("the netherlands", "NL"),
    ("korea", "KR"),
    ("republic of korea", "KR"),
    ("ivory coast", "CI"),
    ("cote d'ivoire", "CI"),
    ("turkiye", "TR"),
    ("russian federation", "RU"),
    ("viet nam", "VN"),
    ("swaziland", "SZ"),
    ("eswatini", "SZ"),
    ("macedonia", "MK"),
    ("burma", "MM"),
    ("cabo verde", "CV"),
    ("east timor", "TL"),
    ("vatican city", "VA"),
    ("vatican", "VA"),
    ("democratic republic of the congo", "CD"),
];

static BY_CODE: LazyLock<HashMap<&'static str, &'static PhoneCountry>> =
    LazyLock::new(|| PHONE_COUNTRIES.iter().map(|c| (c.code, c)).collect());
static BY_NAME: LazyLock<HashMap<String, &'static PhoneCountry>> =
    LazyLock::new(|| PHONE_COUNTRIES.iter().map(|c| (plain(c.name), c)).collect());

/// The country with that ISO code (any case, spaces around ignored); `None` when unknown or empty.
pub fn phone_country(code: &str) -> Option<&'static PhoneCountry> {
    BY_CODE.get(strip(code).to_uppercase().as_str()).copied()
}

/// The country with exactly that name, ignoring case, accents and spaces around; `None` when unknown or empty.
pub fn country_named(name: &str) -> Option<&'static PhoneCountry> {
    BY_NAME.get(&plain(strip(name))).copied()
}

/// Case- and accent-free, so "reunion" finds "Réunion": case-folded, decomposed (NFKD), combining marks dropped.
pub fn plain(text: &str) -> String {
    casefold(text)
        .nfkd()
        .filter(|c| canonical_combining_class(*c) == 0)
        .collect()
}

/// The country a venue address calls `name`: a listed name or an alias ("Czech Republic", "Holland", "UK").
pub fn country_called(name: &str) -> Option<&'static PhoneCountry> {
    let plain_name = plain(strip(name).trim_end_matches('.'));
    match COUNTRY_ALIASES
        .iter()
        .find(|(alias, _)| *alias == plain_name)
    {
        Some((_, code)) => phone_country(code),
        None => BY_NAME.get(&plain_name).copied(),
    }
}

/// The country an address ends with ("..., Elx, Spain" → Spain); `None` when it ends with something else.
pub fn country_in_address(address: &str) -> Option<&'static PhoneCountry> {
    country_called(address.rsplit(',').next().unwrap_or(address))
}

/// Countries whose name contains `query`, whose ISO code is it, or whose dialling code starts with it. An empty
/// query matches every country; the order stays alphabetical.
pub fn search_phone_countries(query: &str) -> Vec<&'static PhoneCountry> {
    let needle = plain(strip(query));
    if needle.is_empty() {
        return PHONE_COUNTRIES.iter().collect();
    }
    let digits = needle.strip_prefix('+').unwrap_or(&needle);
    let numeric = !digits.is_empty() && digits.chars().all(is_digit);
    PHONE_COUNTRIES
        .iter()
        .filter(|c| {
            plain(c.name).contains(&needle)
                || needle == casefold(c.code)
                || (numeric && c.dial.to_string().starts_with(digits))
        })
        .collect()
}
