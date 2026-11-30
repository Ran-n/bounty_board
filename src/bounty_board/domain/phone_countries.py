#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/05 14:30:45.144597
Revised: 2026/11/15 00:17:50.416060

Countries a phone number can belong to, with their dialling codes.

Generated from libphonenumber's supported regions (dialling codes) and
flagcdn.com's country names; regions without a flag (Ascension, Tristan da
Cunha) are left out. Several countries share a code (+1, +44, +7), which is
why players store the country, not the code.
"""

import unicodedata
from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class PhoneCountry:
    code: str
    """ISO 3166-1 alpha-2, upper case."""
    name: str
    dial: int

    @property
    def dial_code(self) -> str:
        return f"+{self.dial}"


PHONE_COUNTRIES: tuple[PhoneCountry, ...] = (
    PhoneCountry("AF", "Afghanistan", 93),
    PhoneCountry("AL", "Albania", 355),
    PhoneCountry("DZ", "Algeria", 213),
    PhoneCountry("AS", "American Samoa", 1),
    PhoneCountry("AD", "Andorra", 376),
    PhoneCountry("AO", "Angola", 244),
    PhoneCountry("AI", "Anguilla", 1),
    PhoneCountry("AG", "Antigua and Barbuda", 1),
    PhoneCountry("AR", "Argentina", 54),
    PhoneCountry("AM", "Armenia", 374),
    PhoneCountry("AW", "Aruba", 297),
    PhoneCountry("AU", "Australia", 61),
    PhoneCountry("AT", "Austria", 43),
    PhoneCountry("AZ", "Azerbaijan", 994),
    PhoneCountry("BS", "Bahamas", 1),
    PhoneCountry("BH", "Bahrain", 973),
    PhoneCountry("BD", "Bangladesh", 880),
    PhoneCountry("BB", "Barbados", 1),
    PhoneCountry("BY", "Belarus", 375),
    PhoneCountry("BE", "Belgium", 32),
    PhoneCountry("BZ", "Belize", 501),
    PhoneCountry("BJ", "Benin", 229),
    PhoneCountry("BM", "Bermuda", 1),
    PhoneCountry("BT", "Bhutan", 975),
    PhoneCountry("BO", "Bolivia", 591),
    PhoneCountry("BA", "Bosnia and Herzegovina", 387),
    PhoneCountry("BW", "Botswana", 267),
    PhoneCountry("BR", "Brazil", 55),
    PhoneCountry("IO", "British Indian Ocean Territory", 246),
    PhoneCountry("VG", "British Virgin Islands", 1),
    PhoneCountry("BN", "Brunei", 673),
    PhoneCountry("BG", "Bulgaria", 359),
    PhoneCountry("BF", "Burkina Faso", 226),
    PhoneCountry("BI", "Burundi", 257),
    PhoneCountry("KH", "Cambodia", 855),
    PhoneCountry("CM", "Cameroon", 237),
    PhoneCountry("CA", "Canada", 1),
    PhoneCountry("CV", "Cape Verde", 238),
    PhoneCountry("BQ", "Caribbean Netherlands", 599),
    PhoneCountry("KY", "Cayman Islands", 1),
    PhoneCountry("CF", "Central African Republic", 236),
    PhoneCountry("TD", "Chad", 235),
    PhoneCountry("CL", "Chile", 56),
    PhoneCountry("CN", "China", 86),
    PhoneCountry("CX", "Christmas Island", 61),
    PhoneCountry("CC", "Cocos (Keeling) Islands", 61),
    PhoneCountry("CO", "Colombia", 57),
    PhoneCountry("KM", "Comoros", 269),
    PhoneCountry("CK", "Cook Islands", 682),
    PhoneCountry("CR", "Costa Rica", 506),
    PhoneCountry("HR", "Croatia", 385),
    PhoneCountry("CU", "Cuba", 53),
    PhoneCountry("CW", "Curaçao", 599),
    PhoneCountry("CY", "Cyprus", 357),
    PhoneCountry("CZ", "Czechia", 420),
    PhoneCountry("CI", "Côte d'Ivoire (Ivory Coast)", 225),
    PhoneCountry("CD", "DR Congo", 243),
    PhoneCountry("DK", "Denmark", 45),
    PhoneCountry("DJ", "Djibouti", 253),
    PhoneCountry("DM", "Dominica", 1),
    PhoneCountry("DO", "Dominican Republic", 1),
    PhoneCountry("EC", "Ecuador", 593),
    PhoneCountry("EG", "Egypt", 20),
    PhoneCountry("SV", "El Salvador", 503),
    PhoneCountry("GQ", "Equatorial Guinea", 240),
    PhoneCountry("ER", "Eritrea", 291),
    PhoneCountry("EE", "Estonia", 372),
    PhoneCountry("SZ", "Eswatini (Swaziland)", 268),
    PhoneCountry("ET", "Ethiopia", 251),
    PhoneCountry("FK", "Falkland Islands", 500),
    PhoneCountry("FO", "Faroe Islands", 298),
    PhoneCountry("FJ", "Fiji", 679),
    PhoneCountry("FI", "Finland", 358),
    PhoneCountry("FR", "France", 33),
    PhoneCountry("GF", "French Guiana", 594),
    PhoneCountry("PF", "French Polynesia", 689),
    PhoneCountry("GA", "Gabon", 241),
    PhoneCountry("GM", "Gambia", 220),
    PhoneCountry("GE", "Georgia", 995),
    PhoneCountry("DE", "Germany", 49),
    PhoneCountry("GH", "Ghana", 233),
    PhoneCountry("GI", "Gibraltar", 350),
    PhoneCountry("GR", "Greece", 30),
    PhoneCountry("GL", "Greenland", 299),
    PhoneCountry("GD", "Grenada", 1),
    PhoneCountry("GP", "Guadeloupe", 590),
    PhoneCountry("GU", "Guam", 1),
    PhoneCountry("GT", "Guatemala", 502),
    PhoneCountry("GG", "Guernsey", 44),
    PhoneCountry("GN", "Guinea", 224),
    PhoneCountry("GW", "Guinea-Bissau", 245),
    PhoneCountry("GY", "Guyana", 592),
    PhoneCountry("HT", "Haiti", 509),
    PhoneCountry("HN", "Honduras", 504),
    PhoneCountry("HK", "Hong Kong", 852),
    PhoneCountry("HU", "Hungary", 36),
    PhoneCountry("IS", "Iceland", 354),
    PhoneCountry("IN", "India", 91),
    PhoneCountry("ID", "Indonesia", 62),
    PhoneCountry("IR", "Iran", 98),
    PhoneCountry("IQ", "Iraq", 964),
    PhoneCountry("IE", "Ireland", 353),
    PhoneCountry("IM", "Isle of Man", 44),
    PhoneCountry("IL", "Israel", 972),
    PhoneCountry("IT", "Italy", 39),
    PhoneCountry("JM", "Jamaica", 1),
    PhoneCountry("JP", "Japan", 81),
    PhoneCountry("JE", "Jersey", 44),
    PhoneCountry("JO", "Jordan", 962),
    PhoneCountry("KZ", "Kazakhstan", 7),
    PhoneCountry("KE", "Kenya", 254),
    PhoneCountry("KI", "Kiribati", 686),
    PhoneCountry("XK", "Kosovo", 383),
    PhoneCountry("KW", "Kuwait", 965),
    PhoneCountry("KG", "Kyrgyzstan", 996),
    PhoneCountry("LA", "Laos", 856),
    PhoneCountry("LV", "Latvia", 371),
    PhoneCountry("LB", "Lebanon", 961),
    PhoneCountry("LS", "Lesotho", 266),
    PhoneCountry("LR", "Liberia", 231),
    PhoneCountry("LY", "Libya", 218),
    PhoneCountry("LI", "Liechtenstein", 423),
    PhoneCountry("LT", "Lithuania", 370),
    PhoneCountry("LU", "Luxembourg", 352),
    PhoneCountry("MO", "Macau", 853),
    PhoneCountry("MG", "Madagascar", 261),
    PhoneCountry("MW", "Malawi", 265),
    PhoneCountry("MY", "Malaysia", 60),
    PhoneCountry("MV", "Maldives", 960),
    PhoneCountry("ML", "Mali", 223),
    PhoneCountry("MT", "Malta", 356),
    PhoneCountry("MH", "Marshall Islands", 692),
    PhoneCountry("MQ", "Martinique", 596),
    PhoneCountry("MR", "Mauritania", 222),
    PhoneCountry("MU", "Mauritius", 230),
    PhoneCountry("YT", "Mayotte", 262),
    PhoneCountry("MX", "Mexico", 52),
    PhoneCountry("FM", "Micronesia", 691),
    PhoneCountry("MD", "Moldova", 373),
    PhoneCountry("MC", "Monaco", 377),
    PhoneCountry("MN", "Mongolia", 976),
    PhoneCountry("ME", "Montenegro", 382),
    PhoneCountry("MS", "Montserrat", 1),
    PhoneCountry("MA", "Morocco", 212),
    PhoneCountry("MZ", "Mozambique", 258),
    PhoneCountry("MM", "Myanmar", 95),
    PhoneCountry("NA", "Namibia", 264),
    PhoneCountry("NR", "Nauru", 674),
    PhoneCountry("NP", "Nepal", 977),
    PhoneCountry("NL", "Netherlands", 31),
    PhoneCountry("NC", "New Caledonia", 687),
    PhoneCountry("NZ", "New Zealand", 64),
    PhoneCountry("NI", "Nicaragua", 505),
    PhoneCountry("NE", "Niger", 227),
    PhoneCountry("NG", "Nigeria", 234),
    PhoneCountry("NU", "Niue", 683),
    PhoneCountry("NF", "Norfolk Island", 672),
    PhoneCountry("KP", "North Korea", 850),
    PhoneCountry("MK", "North Macedonia", 389),
    PhoneCountry("MP", "Northern Mariana Islands", 1),
    PhoneCountry("NO", "Norway", 47),
    PhoneCountry("OM", "Oman", 968),
    PhoneCountry("PK", "Pakistan", 92),
    PhoneCountry("PW", "Palau", 680),
    PhoneCountry("PS", "Palestine", 970),
    PhoneCountry("PA", "Panama", 507),
    PhoneCountry("PG", "Papua New Guinea", 675),
    PhoneCountry("PY", "Paraguay", 595),
    PhoneCountry("PE", "Peru", 51),
    PhoneCountry("PH", "Philippines", 63),
    PhoneCountry("PL", "Poland", 48),
    PhoneCountry("PT", "Portugal", 351),
    PhoneCountry("PR", "Puerto Rico", 1),
    PhoneCountry("QA", "Qatar", 974),
    PhoneCountry("CG", "Republic of the Congo", 242),
    PhoneCountry("RO", "Romania", 40),
    PhoneCountry("RU", "Russia", 7),
    PhoneCountry("RW", "Rwanda", 250),
    PhoneCountry("RE", "Réunion", 262),
    PhoneCountry("BL", "Saint Barthélemy", 590),
    PhoneCountry("SH", "Saint Helena, Ascension and Tristan da Cunha", 290),
    PhoneCountry("KN", "Saint Kitts and Nevis", 1),
    PhoneCountry("LC", "Saint Lucia", 1),
    PhoneCountry("MF", "Saint Martin", 590),
    PhoneCountry("PM", "Saint Pierre and Miquelon", 508),
    PhoneCountry("VC", "Saint Vincent and the Grenadines", 1),
    PhoneCountry("WS", "Samoa", 685),
    PhoneCountry("SM", "San Marino", 378),
    PhoneCountry("SA", "Saudi Arabia", 966),
    PhoneCountry("SN", "Senegal", 221),
    PhoneCountry("RS", "Serbia", 381),
    PhoneCountry("SC", "Seychelles", 248),
    PhoneCountry("SL", "Sierra Leone", 232),
    PhoneCountry("SG", "Singapore", 65),
    PhoneCountry("SX", "Sint Maarten", 1),
    PhoneCountry("SK", "Slovakia", 421),
    PhoneCountry("SI", "Slovenia", 386),
    PhoneCountry("SB", "Solomon Islands", 677),
    PhoneCountry("SO", "Somalia", 252),
    PhoneCountry("ZA", "South Africa", 27),
    PhoneCountry("KR", "South Korea", 82),
    PhoneCountry("SS", "South Sudan", 211),
    PhoneCountry("ES", "Spain", 34),
    PhoneCountry("LK", "Sri Lanka", 94),
    PhoneCountry("SD", "Sudan", 249),
    PhoneCountry("SR", "Suriname", 597),
    PhoneCountry("SJ", "Svalbard and Jan Mayen", 47),
    PhoneCountry("SE", "Sweden", 46),
    PhoneCountry("CH", "Switzerland", 41),
    PhoneCountry("SY", "Syria", 963),
    PhoneCountry("ST", "São Tomé and Príncipe", 239),
    PhoneCountry("TW", "Taiwan", 886),
    PhoneCountry("TJ", "Tajikistan", 992),
    PhoneCountry("TZ", "Tanzania", 255),
    PhoneCountry("TH", "Thailand", 66),
    PhoneCountry("TL", "Timor-Leste", 670),
    PhoneCountry("TG", "Togo", 228),
    PhoneCountry("TK", "Tokelau", 690),
    PhoneCountry("TO", "Tonga", 676),
    PhoneCountry("TT", "Trinidad and Tobago", 1),
    PhoneCountry("TN", "Tunisia", 216),
    PhoneCountry("TR", "Turkey", 90),
    PhoneCountry("TM", "Turkmenistan", 993),
    PhoneCountry("TC", "Turks and Caicos Islands", 1),
    PhoneCountry("TV", "Tuvalu", 688),
    PhoneCountry("UG", "Uganda", 256),
    PhoneCountry("UA", "Ukraine", 380),
    PhoneCountry("AE", "United Arab Emirates", 971),
    PhoneCountry("GB", "United Kingdom", 44),
    PhoneCountry("US", "United States", 1),
    PhoneCountry("VI", "United States Virgin Islands", 1),
    PhoneCountry("UY", "Uruguay", 598),
    PhoneCountry("UZ", "Uzbekistan", 998),
    PhoneCountry("VU", "Vanuatu", 678),
    PhoneCountry("VA", "Vatican City (Holy See)", 39),
    PhoneCountry("VE", "Venezuela", 58),
    PhoneCountry("VN", "Vietnam", 84),
    PhoneCountry("WF", "Wallis and Futuna", 681),
    PhoneCountry("EH", "Western Sahara", 212),
    PhoneCountry("YE", "Yemen", 967),
    PhoneCountry("ZM", "Zambia", 260),
    PhoneCountry("ZW", "Zimbabwe", 263),
    PhoneCountry("AX", "Åland Islands", 358),
)
"""Sorted by name (Åland Islands last: Å sorts after Z)."""

_BY_CODE = {c.code: c for c in PHONE_COUNTRIES}


def phone_country(code: str) -> PhoneCountry | None:
    """The country with that ISO code (any case); ``None`` when unknown or empty."""
    return _BY_CODE.get(code.strip().upper())


def country_named(name: str) -> PhoneCountry | None:
    """The country with exactly that name, ignoring case, accents and spaces; ``None`` when unknown or empty."""
    return _BY_NAME.get(_plain(name.strip()))


def _plain(text: str) -> str:
    """Case- and accent-free, so "reunion" finds "Réunion"."""
    return "".join(ch for ch in unicodedata.normalize("NFKD", text.casefold()) if not unicodedata.combining(ch))


_BY_NAME = {_plain(c.name): c for c in PHONE_COUNTRIES}


COUNTRY_ALIASES = {
    "usa": "US",
    "u.s.a": "US",
    "us": "US",
    "u.s": "US",
    "united states of america": "US",
    "uk": "GB",
    "u.k": "GB",
    "great britain": "GB",
    "england": "GB",
    "scotland": "GB",
    "wales": "GB",
    "northern ireland": "GB",
    "uae": "AE",
    "czech republic": "CZ",
    "holland": "NL",
    "the netherlands": "NL",
    "korea": "KR",
    "republic of korea": "KR",
    "ivory coast": "CI",
    "cote d'ivoire": "CI",
    "turkiye": "TR",
    "russian federation": "RU",
    "viet nam": "VN",
    "swaziland": "SZ",
    "eswatini": "SZ",
    "macedonia": "MK",
    "burma": "MM",
    "cabo verde": "CV",
    "east timor": "TL",
    "vatican city": "VA",
    "vatican": "VA",
    "democratic republic of the congo": "CD",
}
"""Country spellings venue addresses use that aren't the listed names; keys are in ``_plain`` form. The one table
every address reader shares (``country_in_address``, ``world_regions.region_of``)."""


def country_called(name: str) -> PhoneCountry | None:
    """The country a venue address calls ``name``: a listed name or an alias ("Czech Republic", "Holland", "UK")."""
    plain = _plain(name.strip().rstrip("."))
    alias = COUNTRY_ALIASES.get(plain)
    return phone_country(alias) if alias else _BY_NAME.get(plain)


def country_in_address(address: str) -> PhoneCountry | None:
    """The country an address ends with ("..., Elx, Spain" → Spain); ``None`` when it ends with something else."""
    return country_called(address.rsplit(",", 1)[-1])


def search_phone_countries(query: str) -> tuple[PhoneCountry, ...]:
    """Countries whose name contains ``query``, whose ISO code is it, or whose dialling code starts with it.

    An empty query matches every country; the order stays alphabetical.
    """
    needle = _plain(query.strip())
    if not needle:
        return PHONE_COUNTRIES
    digits = needle.removeprefix("+")
    return tuple(
        c
        for c in PHONE_COUNTRIES
        if needle in _plain(c.name)
        or needle == c.code.casefold()
        or (digits.isdigit() and str(c.dial).startswith(digits))
    )
