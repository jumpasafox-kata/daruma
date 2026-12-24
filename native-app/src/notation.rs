//! Note spellings beyond the plain tracker name: all twenty-one notations the
//! web app offers, ported from `src/tuning.ts` (`NOTATIONS`, the script
//! alphabets, named pitch tables and `noteLabel` / `noteColumns` / `degreeInfo`).
//!
//! Everything here is pure data and pure functions so the tables, widths and
//! labels can be tested without egui.

use crate::tuning::{cents_of, hz_of, step_cents, Tuning};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notation {
    Names,
    Glyph,
    Hex,
    Trigram,
    Maqam,
    Arabic,
    Farsi,
    Cyrillic,
    Chinese,
    Japanese,
    Korean,
    French,
    Spanish,
    Inuit,
    Runic,
    Ogham,
    OldHungarian,
    Coptic,
    Gothic,
    Sargam,
    Jianpu,
}

impl Notation {
    /// Every spelling in the order the tuning panel lists them.
    pub const ALL: [Notation; 21] = [
        Notation::Names,
        Notation::Glyph,
        Notation::Hex,
        Notation::Trigram,
        Notation::Maqam,
        Notation::Arabic,
        Notation::Farsi,
        Notation::Cyrillic,
        Notation::Chinese,
        Notation::Japanese,
        Notation::Korean,
        Notation::French,
        Notation::Spanish,
        Notation::Inuit,
        Notation::Runic,
        Notation::Ogham,
        Notation::OldHungarian,
        Notation::Coptic,
        Notation::Gothic,
        Notation::Sargam,
        Notation::Jianpu,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Notation::Names => "names",
            Notation::Glyph => "glyph",
            Notation::Hex => "hex",
            Notation::Trigram => "trigram",
            Notation::Maqam => "maqam",
            Notation::Arabic => "arabic",
            Notation::Farsi => "farsi",
            Notation::Cyrillic => "cyrillic",
            Notation::Chinese => "chinese",
            Notation::Japanese => "japanese",
            Notation::Korean => "korean",
            Notation::French => "french",
            Notation::Spanish => "spanish",
            Notation::Inuit => "inuit",
            Notation::Runic => "runic",
            Notation::Ogham => "ogham",
            Notation::OldHungarian => "oldhungarian",
            Notation::Coptic => "coptic",
            Notation::Gothic => "gothic",
            Notation::Sargam => "sargam",
            Notation::Jianpu => "jianpu",
        }
    }

    pub fn from_id(id: &str) -> Option<Notation> {
        let id = id.trim().to_ascii_lowercase();
        Notation::ALL.into_iter().find(|n| n.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Notation::Names => "Names",
            Notation::Glyph => "Glyphs",
            Notation::Hex => "Hex",
            Notation::Trigram => "I Ching",
            Notation::Maqam => "Maqam",
            Notation::Arabic => "Arabic",
            Notation::Farsi => "Farsi",
            Notation::Cyrillic => "Russian",
            Notation::Chinese => "Chinese",
            Notation::Japanese => "Japanese",
            Notation::Korean => "Korean",
            Notation::French => "French",
            Notation::Spanish => "Spanish",
            Notation::Inuit => "Inuktitut",
            Notation::Runic => "Runic",
            Notation::Ogham => "Ogham",
            Notation::OldHungarian => "Old Hungarian",
            Notation::Coptic => "Coptic",
            Notation::Gothic => "Gothic",
            Notation::Sargam => "Sargam",
            Notation::Jianpu => "Jianpu",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteColumn {
    pub notation: Notation,
    pub chars: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DegreeName {
    pub label: &'static str,
    pub latin: &'static str,
    pub cents: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaqamDegree {
    pub label: &'static str,
    pub arabic: &'static str,
    pub latin: &'static str,
    pub cents: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptGlyph {
    pub glyph: char,
    pub name: &'static str,
}

const TRIGRAMS: [&str; 8] = [
    "\u{2630}", "\u{2631}", "\u{2632}", "\u{2633}", "\u{2634}", "\u{2635}", "\u{2636}", "\u{2637}",
];

pub const RUNIC_ALPHABET: &[ScriptGlyph] = &[
    ScriptGlyph { glyph: '\u{16A0}', name: "Fehu" },
    ScriptGlyph { glyph: '\u{16A2}', name: "Uruz" },
    ScriptGlyph { glyph: '\u{16A6}', name: "Thurisaz" },
    ScriptGlyph { glyph: '\u{16A8}', name: "Ansuz" },
    ScriptGlyph { glyph: '\u{16B1}', name: "Raidho" },
    ScriptGlyph { glyph: '\u{16B2}', name: "Kaunan" },
    ScriptGlyph { glyph: '\u{16B7}', name: "Gebo" },
    ScriptGlyph { glyph: '\u{16B9}', name: "Wunjo" },
    ScriptGlyph { glyph: '\u{16BA}', name: "Hagalaz" },
    ScriptGlyph { glyph: '\u{16BE}', name: "Naudiz" },
    ScriptGlyph { glyph: '\u{16C1}', name: "Isaz" },
    ScriptGlyph { glyph: '\u{16C3}', name: "Jera" },
    ScriptGlyph { glyph: '\u{16C7}', name: "Eihwaz" },
    ScriptGlyph { glyph: '\u{16C8}', name: "Perthro" },
    ScriptGlyph { glyph: '\u{16C9}', name: "Algiz" },
    ScriptGlyph { glyph: '\u{16CA}', name: "Sowilo" },
    ScriptGlyph { glyph: '\u{16CF}', name: "Tiwaz" },
    ScriptGlyph { glyph: '\u{16D2}', name: "Berkanaz" },
    ScriptGlyph { glyph: '\u{16D6}', name: "Ehwaz" },
    ScriptGlyph { glyph: '\u{16D7}', name: "Mannaz" },
    ScriptGlyph { glyph: '\u{16DA}', name: "Laguz" },
    ScriptGlyph { glyph: '\u{16DC}', name: "Ingwaz" },
    ScriptGlyph { glyph: '\u{16DE}', name: "Dagaz" },
    ScriptGlyph { glyph: '\u{16DF}', name: "Othala" },
];

pub const OGHAM_ALPHABET: &[ScriptGlyph] = &[
    ScriptGlyph { glyph: '\u{1681}', name: "Beith" },
    ScriptGlyph { glyph: '\u{1682}', name: "Luis" },
    ScriptGlyph { glyph: '\u{1683}', name: "Fearn" },
    ScriptGlyph { glyph: '\u{1684}', name: "Sail" },
    ScriptGlyph { glyph: '\u{1685}', name: "Nion" },
    ScriptGlyph { glyph: '\u{1686}', name: "Uath" },
    ScriptGlyph { glyph: '\u{1687}', name: "Dair" },
    ScriptGlyph { glyph: '\u{1688}', name: "Tinne" },
    ScriptGlyph { glyph: '\u{1689}', name: "Coll" },
    ScriptGlyph { glyph: '\u{168A}', name: "Ceirt" },
    ScriptGlyph { glyph: '\u{168B}', name: "Muin" },
    ScriptGlyph { glyph: '\u{168C}', name: "Gort" },
    ScriptGlyph { glyph: '\u{168D}', name: "nG\u{e9}adal" },
    ScriptGlyph { glyph: '\u{168E}', name: "Straif" },
    ScriptGlyph { glyph: '\u{168F}', name: "Ruis" },
    ScriptGlyph { glyph: '\u{1690}', name: "Ailm" },
    ScriptGlyph { glyph: '\u{1691}', name: "Onn" },
    ScriptGlyph { glyph: '\u{1692}', name: "\u{da}r" },
    ScriptGlyph { glyph: '\u{1693}', name: "Eadhadh" },
    ScriptGlyph { glyph: '\u{1694}', name: "Iodhadh" },
];

pub const GOTHIC_ALPHABET: &[ScriptGlyph] = &[
    ScriptGlyph { glyph: '\u{10330}', name: "A" },
    ScriptGlyph { glyph: '\u{10331}', name: "B" },
    ScriptGlyph { glyph: '\u{10332}', name: "G" },
    ScriptGlyph { glyph: '\u{10333}', name: "D" },
    ScriptGlyph { glyph: '\u{10334}', name: "E" },
    ScriptGlyph { glyph: '\u{10335}', name: "Q" },
    ScriptGlyph { glyph: '\u{10336}', name: "Z" },
    ScriptGlyph { glyph: '\u{10337}', name: "H" },
    ScriptGlyph { glyph: '\u{10338}', name: "TH" },
    ScriptGlyph { glyph: '\u{10339}', name: "I" },
    ScriptGlyph { glyph: '\u{1033A}', name: "K" },
    ScriptGlyph { glyph: '\u{1033B}', name: "L" },
    ScriptGlyph { glyph: '\u{1033C}', name: "M" },
    ScriptGlyph { glyph: '\u{1033D}', name: "N" },
    ScriptGlyph { glyph: '\u{1033E}', name: "J" },
    ScriptGlyph { glyph: '\u{1033F}', name: "U" },
    ScriptGlyph { glyph: '\u{10340}', name: "P" },
    ScriptGlyph { glyph: '\u{10342}', name: "R" },
    ScriptGlyph { glyph: '\u{10343}', name: "S" },
    ScriptGlyph { glyph: '\u{10344}', name: "T" },
    ScriptGlyph { glyph: '\u{10345}', name: "W" },
    ScriptGlyph { glyph: '\u{10346}', name: "F" },
    ScriptGlyph { glyph: '\u{10347}', name: "X" },
    ScriptGlyph { glyph: '\u{10348}', name: "HW" },
    ScriptGlyph { glyph: '\u{10349}', name: "O" },
];

pub const COPTIC_ALPHABET: &[ScriptGlyph] = &[
    ScriptGlyph { glyph: '\u{2C80}', name: "Alfa" },
    ScriptGlyph { glyph: '\u{2C82}', name: "Vida" },
    ScriptGlyph { glyph: '\u{2C84}', name: "Gamma" },
    ScriptGlyph { glyph: '\u{2C86}', name: "Dalda" },
    ScriptGlyph { glyph: '\u{2C88}', name: "Eie" },
    ScriptGlyph { glyph: '\u{2C8A}', name: "Sou" },
    ScriptGlyph { glyph: '\u{2C8C}', name: "Zata" },
    ScriptGlyph { glyph: '\u{2C8E}', name: "Hate" },
    ScriptGlyph { glyph: '\u{2C90}', name: "Thethe" },
    ScriptGlyph { glyph: '\u{2C92}', name: "Iauda" },
    ScriptGlyph { glyph: '\u{2C94}', name: "Kapa" },
    ScriptGlyph { glyph: '\u{2C96}', name: "Laula" },
    ScriptGlyph { glyph: '\u{2C98}', name: "Mi" },
    ScriptGlyph { glyph: '\u{2C9A}', name: "Ni" },
    ScriptGlyph { glyph: '\u{2C9C}', name: "Ksi" },
    ScriptGlyph { glyph: '\u{2C9E}', name: "O" },
    ScriptGlyph { glyph: '\u{2CA0}', name: "Pi" },
    ScriptGlyph { glyph: '\u{2CA2}', name: "Ro" },
    ScriptGlyph { glyph: '\u{2CA4}', name: "Sima" },
    ScriptGlyph { glyph: '\u{2CA6}', name: "Tau" },
    ScriptGlyph { glyph: '\u{2CA8}', name: "Ua" },
    ScriptGlyph { glyph: '\u{2CAA}', name: "Fi" },
    ScriptGlyph { glyph: '\u{2CAC}', name: "Khi" },
    ScriptGlyph { glyph: '\u{2CAE}', name: "Psi" },
    ScriptGlyph { glyph: '\u{2CB0}', name: "Oou" },
    ScriptGlyph { glyph: '\u{3E2}', name: "Shai" },
    ScriptGlyph { glyph: '\u{3E4}', name: "Fai" },
    ScriptGlyph { glyph: '\u{3E6}', name: "Khei" },
    ScriptGlyph { glyph: '\u{3E8}', name: "Hori" },
    ScriptGlyph { glyph: '\u{3EA}', name: "Gangia" },
    ScriptGlyph { glyph: '\u{3EC}', name: "Shima" },
    ScriptGlyph { glyph: '\u{3EE}', name: "Dei" },
];

pub const OLD_HUNGARIAN_ALPHABET: &[ScriptGlyph] = &[
    ScriptGlyph { glyph: '\u{10C80}', name: "A" },
    ScriptGlyph { glyph: '\u{10C81}', name: "AA" },
    ScriptGlyph { glyph: '\u{10C82}', name: "EB" },
    ScriptGlyph { glyph: '\u{10C83}', name: "AMB" },
    ScriptGlyph { glyph: '\u{10C84}', name: "EC" },
    ScriptGlyph { glyph: '\u{10C85}', name: "ENC" },
    ScriptGlyph { glyph: '\u{10C86}', name: "ECS" },
    ScriptGlyph { glyph: '\u{10C87}', name: "ED" },
    ScriptGlyph { glyph: '\u{10C88}', name: "AND" },
    ScriptGlyph { glyph: '\u{10C89}', name: "E" },
    ScriptGlyph { glyph: '\u{10C8A}', name: "CLOSE E" },
    ScriptGlyph { glyph: '\u{10C8B}', name: "EE" },
    ScriptGlyph { glyph: '\u{10C8C}', name: "EF" },
    ScriptGlyph { glyph: '\u{10C8D}', name: "EG" },
    ScriptGlyph { glyph: '\u{10C8E}', name: "EGY" },
    ScriptGlyph { glyph: '\u{10C8F}', name: "EH" },
    ScriptGlyph { glyph: '\u{10C90}', name: "I" },
    ScriptGlyph { glyph: '\u{10C91}', name: "II" },
    ScriptGlyph { glyph: '\u{10C92}', name: "EJ" },
    ScriptGlyph { glyph: '\u{10C93}', name: "EK" },
    ScriptGlyph { glyph: '\u{10C94}', name: "AK" },
    ScriptGlyph { glyph: '\u{10C95}', name: "UNK" },
    ScriptGlyph { glyph: '\u{10C96}', name: "EL" },
    ScriptGlyph { glyph: '\u{10C97}', name: "ELY" },
    ScriptGlyph { glyph: '\u{10C98}', name: "EM" },
    ScriptGlyph { glyph: '\u{10C99}', name: "EN" },
    ScriptGlyph { glyph: '\u{10C9A}', name: "ENY" },
    ScriptGlyph { glyph: '\u{10C9B}', name: "O" },
    ScriptGlyph { glyph: '\u{10C9C}', name: "OO" },
    ScriptGlyph { glyph: '\u{10C9D}', name: "NIKOLSBURG OE" },
    ScriptGlyph { glyph: '\u{10C9E}', name: "RUDIMENTA OE" },
    ScriptGlyph { glyph: '\u{10C9F}', name: "OEE" },
    ScriptGlyph { glyph: '\u{10CA0}', name: "EP" },
    ScriptGlyph { glyph: '\u{10CA1}', name: "EMP" },
    ScriptGlyph { glyph: '\u{10CA2}', name: "ER" },
    ScriptGlyph { glyph: '\u{10CA3}', name: "SHORT ER" },
    ScriptGlyph { glyph: '\u{10CA4}', name: "ES" },
    ScriptGlyph { glyph: '\u{10CA5}', name: "ESZ" },
    ScriptGlyph { glyph: '\u{10CA6}', name: "ET" },
    ScriptGlyph { glyph: '\u{10CA7}', name: "ENT" },
    ScriptGlyph { glyph: '\u{10CA8}', name: "ETY" },
    ScriptGlyph { glyph: '\u{10CA9}', name: "ECH" },
    ScriptGlyph { glyph: '\u{10CAA}', name: "U" },
    ScriptGlyph { glyph: '\u{10CAB}', name: "UU" },
    ScriptGlyph { glyph: '\u{10CAC}', name: "NIKOLSBURG UE" },
    ScriptGlyph { glyph: '\u{10CAD}', name: "RUDIMENTA UE" },
    ScriptGlyph { glyph: '\u{10CAE}', name: "EV" },
    ScriptGlyph { glyph: '\u{10CAF}', name: "EZ" },
    ScriptGlyph { glyph: '\u{10CB0}', name: "EZS" },
    ScriptGlyph { glyph: '\u{10CB1}', name: "ENT-SHAPED SIGN" },
    ScriptGlyph { glyph: '\u{10CB2}', name: "US" },
];

pub const CHINESE_LU: &[DegreeName] = &[
    DegreeName { label: "\u{9EC3}\u{9418}", latin: "huangzhong", cents: 900.0 },
    DegreeName { label: "\u{5927}\u{5442}", latin: "dal\u{fc}", cents: 1000.0 },
    DegreeName { label: "\u{592A}\u{7C07}", latin: "taicu", cents: 1100.0 },
    DegreeName { label: "\u{593E}\u{9418}", latin: "jiazhong", cents: 0.0 },
    DegreeName { label: "\u{59D1}\u{6D17}", latin: "guxi", cents: 100.0 },
    DegreeName { label: "\u{4EF2}\u{5442}", latin: "zhongl\u{fc}", cents: 200.0 },
    DegreeName { label: "\u{8564}\u{8CD3}", latin: "ruibin", cents: 300.0 },
    DegreeName { label: "\u{6797}\u{9418}", latin: "linzhong", cents: 400.0 },
    DegreeName { label: "\u{5937}\u{5247}", latin: "yize", cents: 500.0 },
    DegreeName { label: "\u{5357}\u{5442}", latin: "nanl\u{fc}", cents: 600.0 },
    DegreeName { label: "\u{7121}\u{5C04}", latin: "wuyi", cents: 700.0 },
    DegreeName { label: "\u{61C9}\u{9418}", latin: "yingzhong", cents: 800.0 },
];

pub const JAPANESE_RITSU: &[DegreeName] = &[
    DegreeName { label: "\u{58F1}\u{8D8A}", latin: "ichikotsu", cents: 200.0 },
    DegreeName { label: "\u{65AD}\u{91D1}", latin: "tankin", cents: 300.0 },
    DegreeName { label: "\u{5E73}\u{8ABF}", latin: "hy\u{14d}j\u{14d}", cents: 400.0 },
    DegreeName { label: "\u{52DD}\u{7D76}", latin: "sh\u{14d}zetsu", cents: 500.0 },
    DegreeName { label: "\u{4E0B}\u{7121}", latin: "shimo-mu", cents: 600.0 },
    DegreeName { label: "\u{53CC}\u{8ABF}", latin: "s\u{14d}j\u{14d}", cents: 700.0 },
    DegreeName { label: "\u{9CE7}\u{9418}", latin: "fush\u{14d}", cents: 800.0 },
    DegreeName { label: "\u{9EC4}\u{9418}", latin: "\u{14d}shiki", cents: 900.0 },
    DegreeName { label: "\u{9E1E}\u{93E1}", latin: "rankei", cents: 1000.0 },
    DegreeName { label: "\u{76E4}\u{6E09}", latin: "banshiki", cents: 1100.0 },
    DegreeName { label: "\u{795E}\u{4ED9}", latin: "shinsen", cents: 0.0 },
    DegreeName { label: "\u{4E0A}\u{7121}", latin: "kami-mu", cents: 100.0 },
];

pub const KOREAN_YUL: &[DegreeName] = &[
    DegreeName { label: "\u{D669}\u{C885}", latin: "hwangjong (\u{9EC3}\u{9418})", cents: 300.0 },
    DegreeName { label: "\u{B300}\u{B824}", latin: "daeryeo (\u{5927}\u{5442})", cents: 400.0 },
    DegreeName { label: "\u{D0DC}\u{C8FC}", latin: "taeju (\u{592A}\u{7C07})", cents: 500.0 },
    DegreeName { label: "\u{D611}\u{C885}", latin: "hyeopjong (\u{593E}\u{9418})", cents: 600.0 },
    DegreeName { label: "\u{ACE0}\u{C120}", latin: "goseon (\u{59D1}\u{6D17})", cents: 700.0 },
    DegreeName { label: "\u{C911}\u{B824}", latin: "jungnyeo (\u{4EF2}\u{5442})", cents: 800.0 },
    DegreeName { label: "\u{C720}\u{BE48}", latin: "yubin (\u{8564}\u{8CD3})", cents: 900.0 },
    DegreeName { label: "\u{C784}\u{C885}", latin: "imjong (\u{6797}\u{9418})", cents: 1000.0 },
    DegreeName { label: "\u{C774}\u{CE59}", latin: "ichik (\u{5937}\u{5247})", cents: 1100.0 },
    DegreeName { label: "\u{B0A8}\u{B824}", latin: "namnyeo (\u{5357}\u{5442})", cents: 0.0 },
    DegreeName { label: "\u{BB34}\u{C5ED}", latin: "muyeok (\u{7121}\u{5C04})", cents: 100.0 },
    DegreeName { label: "\u{C751}\u{C885}", latin: "eungjong (\u{61C9}\u{9418})", cents: 200.0 },
];

pub const CYRILLIC_NOTES: &[DegreeName] = &[
    DegreeName { label: "\u{414}\u{41E}", latin: "do", cents: 0.0 },
    DegreeName { label: "\u{414}\u{41E}\u{266F}", latin: "do-diez", cents: 100.0 },
    DegreeName { label: "\u{420}\u{415}", latin: "re", cents: 200.0 },
    DegreeName { label: "\u{420}\u{415}\u{266F}", latin: "re-diez", cents: 300.0 },
    DegreeName { label: "\u{41C}\u{418}", latin: "mi", cents: 400.0 },
    DegreeName { label: "\u{424}\u{410}", latin: "fa", cents: 500.0 },
    DegreeName { label: "\u{424}\u{410}\u{266F}", latin: "fa-diez", cents: 600.0 },
    DegreeName { label: "\u{421}\u{41E}\u{41B}\u{42C}", latin: "sol", cents: 700.0 },
    DegreeName { label: "\u{421}\u{41E}\u{41B}\u{42C}\u{266F}", latin: "sol-diez", cents: 800.0 },
    DegreeName { label: "\u{41B}\u{42F}", latin: "lya", cents: 900.0 },
    DegreeName { label: "\u{41B}\u{42F}\u{266F}", latin: "lya-diez", cents: 1000.0 },
    DegreeName { label: "\u{421}\u{418}", latin: "si", cents: 1100.0 },
];

pub const FRENCH_NOTES: &[DegreeName] = &[
    DegreeName { label: "Do", latin: "do", cents: 0.0 },
    DegreeName { label: "Do\u{266F}", latin: "do di\u{e8}se", cents: 100.0 },
    DegreeName { label: "R\u{e9}", latin: "r\u{e9}", cents: 200.0 },
    DegreeName { label: "R\u{e9}\u{266F}", latin: "r\u{e9} di\u{e8}se", cents: 300.0 },
    DegreeName { label: "Mi", latin: "mi", cents: 400.0 },
    DegreeName { label: "Fa", latin: "fa", cents: 500.0 },
    DegreeName { label: "Fa\u{266F}", latin: "fa di\u{e8}se", cents: 600.0 },
    DegreeName { label: "Sol", latin: "sol", cents: 700.0 },
    DegreeName { label: "Sol\u{266F}", latin: "sol di\u{e8}se", cents: 800.0 },
    DegreeName { label: "La", latin: "la", cents: 900.0 },
    DegreeName { label: "La\u{266F}", latin: "la di\u{e8}se", cents: 1000.0 },
    DegreeName { label: "Si", latin: "si", cents: 1100.0 },
];

pub const SPANISH_NOTES: &[DegreeName] = &[
    DegreeName { label: "Do", latin: "do", cents: 0.0 },
    DegreeName { label: "Do\u{266F}", latin: "do sostenido", cents: 100.0 },
    DegreeName { label: "Re", latin: "re", cents: 200.0 },
    DegreeName { label: "Re\u{266F}", latin: "re sostenido", cents: 300.0 },
    DegreeName { label: "Mi", latin: "mi", cents: 400.0 },
    DegreeName { label: "Fa", latin: "fa", cents: 500.0 },
    DegreeName { label: "Fa\u{266F}", latin: "fa sostenido", cents: 600.0 },
    DegreeName { label: "Sol", latin: "sol", cents: 700.0 },
    DegreeName { label: "Sol\u{266F}", latin: "sol sostenido", cents: 800.0 },
    DegreeName { label: "La", latin: "la", cents: 900.0 },
    DegreeName { label: "La\u{266F}", latin: "la sostenido", cents: 1000.0 },
    DegreeName { label: "Si", latin: "si", cents: 1100.0 },
];

pub const ARABIC_NOTES: &[DegreeName] = &[
    DegreeName { label: "\u{62F}\u{648}", latin: "du (do)", cents: 0.0 },
    DegreeName { label: "\u{62F}\u{648}\u{266F}", latin: "du diyez", cents: 100.0 },
    DegreeName { label: "\u{631}\u{64A}", latin: "ri (re)", cents: 200.0 },
    DegreeName { label: "\u{631}\u{64A}\u{266F}", latin: "ri diyez", cents: 300.0 },
    DegreeName { label: "\u{645}\u{64A}", latin: "mi", cents: 400.0 },
    DegreeName { label: "\u{641}\u{627}", latin: "fa", cents: 500.0 },
    DegreeName { label: "\u{641}\u{627}\u{266F}", latin: "fa diyez", cents: 600.0 },
    DegreeName { label: "\u{635}\u{648}\u{644}", latin: "sul (sol)", cents: 700.0 },
    DegreeName { label: "\u{635}\u{648}\u{644}\u{266F}", latin: "sul diyez", cents: 800.0 },
    DegreeName { label: "\u{644}\u{627}", latin: "la", cents: 900.0 },
    DegreeName { label: "\u{644}\u{627}\u{266F}", latin: "la diyez", cents: 1000.0 },
    DegreeName { label: "\u{633}\u{64A}", latin: "si", cents: 1100.0 },
];

pub const FARSI_NOTES: &[DegreeName] = &[
    DegreeName { label: "\u{62F}\u{648}", latin: "do", cents: 0.0 },
    DegreeName { label: "\u{62F}\u{648}\u{266F}", latin: "do diyez", cents: 100.0 },
    DegreeName { label: "\u{631}", latin: "re", cents: 200.0 },
    DegreeName { label: "\u{631}\u{266F}", latin: "re diyez", cents: 300.0 },
    DegreeName { label: "\u{645}\u{6CC}", latin: "mi", cents: 400.0 },
    DegreeName { label: "\u{641}\u{627}", latin: "fa", cents: 500.0 },
    DegreeName { label: "\u{641}\u{627}\u{266F}", latin: "fa diyez", cents: 600.0 },
    DegreeName { label: "\u{633}\u{644}", latin: "sol", cents: 700.0 },
    DegreeName { label: "\u{633}\u{644}\u{266F}", latin: "sol diyez", cents: 800.0 },
    DegreeName { label: "\u{644}\u{627}", latin: "la", cents: 900.0 },
    DegreeName { label: "\u{644}\u{627}\u{266F}", latin: "la diyez", cents: 1000.0 },
    DegreeName { label: "\u{633}\u{6CC}", latin: "si", cents: 1100.0 },
];

pub const INUIT_NOTES: &[DegreeName] = &[
    DegreeName { label: "\u{1450}", latin: "tu (do)", cents: 0.0 },
    DegreeName { label: "\u{1546}", latin: "ri (re)", cents: 200.0 },
    DegreeName { label: "\u{14A5}", latin: "mi", cents: 400.0 },
    DegreeName { label: "\u{1559}", latin: "fa", cents: 500.0 },
    DegreeName { label: "\u{14F4}\u{14EA}", latin: "sal (sol)", cents: 700.0 },
    DegreeName { label: "\u{14DA}", latin: "la", cents: 900.0 },
    DegreeName { label: "\u{14EF}", latin: "si", cents: 1100.0 },
];

pub const SARGAM_NOTES: &[DegreeName] = &[
    DegreeName { label: "Sa", latin: "shadja", cents: 0.0 },
    DegreeName { label: "re", latin: "komal re", cents: 100.0 },
    DegreeName { label: "Re", latin: "shuddha re", cents: 200.0 },
    DegreeName { label: "ga", latin: "komal ga", cents: 300.0 },
    DegreeName { label: "Ga", latin: "shuddha ga", cents: 400.0 },
    DegreeName { label: "Ma", latin: "shuddha ma", cents: 500.0 },
    DegreeName { label: "Ma'", latin: "tivra ma", cents: 600.0 },
    DegreeName { label: "Pa", latin: "panchama", cents: 700.0 },
    DegreeName { label: "dha", latin: "komal dha", cents: 800.0 },
    DegreeName { label: "Dha", latin: "shuddha dha", cents: 900.0 },
    DegreeName { label: "ni", latin: "komal ni", cents: 1000.0 },
    DegreeName { label: "Ni", latin: "shuddha ni", cents: 1100.0 },
];

pub const JIANPU_NOTES: &[DegreeName] = &[
    DegreeName { label: "1", latin: "do", cents: 0.0 },
    DegreeName { label: "\u{266F}1", latin: "raised do", cents: 100.0 },
    DegreeName { label: "2", latin: "re", cents: 200.0 },
    DegreeName { label: "\u{266F}2", latin: "raised re", cents: 300.0 },
    DegreeName { label: "3", latin: "mi", cents: 400.0 },
    DegreeName { label: "4", latin: "fa", cents: 500.0 },
    DegreeName { label: "\u{266F}4", latin: "raised fa", cents: 600.0 },
    DegreeName { label: "5", latin: "sol", cents: 700.0 },
    DegreeName { label: "\u{266F}5", latin: "raised sol", cents: 800.0 },
    DegreeName { label: "6", latin: "la", cents: 900.0 },
    DegreeName { label: "\u{266F}6", latin: "raised la", cents: 1000.0 },
    DegreeName { label: "7", latin: "ti", cents: 1100.0 },
];

pub const MAQAM_DEGREES: &[MaqamDegree] = &[
    MaqamDegree { label: "RST", arabic: "\u{631}\u{627}\u{633}\u{62A}", latin: "rast", cents: 0.0 },
    MaqamDegree { label: "DUK", arabic: "\u{62F}\u{648}\u{643}\u{627}\u{647}", latin: "dukah", cents: 200.0 },
    MaqamDegree { label: "SIK", arabic: "\u{633}\u{64A}\u{643}\u{627}\u{647}", latin: "sikah", cents: 350.0 },
    MaqamDegree { label: "JAH", arabic: "\u{62C}\u{647}\u{627}\u{631}\u{643}\u{627}\u{647}", latin: "jaharkah", cents: 500.0 },
    MaqamDegree { label: "NAW", arabic: "\u{646}\u{648}\u{627}", latin: "nawa", cents: 700.0 },
    MaqamDegree { label: "HUS", arabic: "\u{62D}\u{633}\u{64A}\u{646}\u{64A}", latin: "husayni", cents: 900.0 },
    MaqamDegree { label: "AWJ", arabic: "\u{639}\u{648}\u{62C}", latin: "awj", cents: 1050.0 },
];

fn script_table(notation: Notation) -> Option<&'static [ScriptGlyph]> {
    match notation {
        Notation::Runic => Some(RUNIC_ALPHABET),
        Notation::Ogham => Some(OGHAM_ALPHABET),
        Notation::OldHungarian => Some(OLD_HUNGARIAN_ALPHABET),
        Notation::Coptic => Some(COPTIC_ALPHABET),
        Notation::Gothic => Some(GOTHIC_ALPHABET),
        _ => None,
    }
}

fn named_table(notation: Notation) -> Option<&'static [DegreeName]> {
    match notation {
        Notation::Cyrillic => Some(CYRILLIC_NOTES),
        Notation::Chinese => Some(CHINESE_LU),
        Notation::Japanese => Some(JAPANESE_RITSU),
        Notation::Korean => Some(KOREAN_YUL),
        Notation::French => Some(FRENCH_NOTES),
        Notation::Spanish => Some(SPANISH_NOTES),
        Notation::Arabic => Some(ARABIC_NOTES),
        Notation::Farsi => Some(FARSI_NOTES),
        Notation::Inuit => Some(INUIT_NOTES),
        Notation::Sargam => Some(SARGAM_NOTES),
        Notation::Jianpu => Some(JIANPU_NOTES),
        _ => None,
    }
}

pub fn braille_step(step: i64) -> Option<char> {
    if !(0..=255).contains(&step) {
        return None;
    }
    char::from_u32(0x2801 + step as u32)
}

fn sentinel(degree: f64) -> Option<&'static str> {
    if degree <= -1.5 {
        Some("CUT")
    } else if degree < 0.0 {
        Some("OFF")
    } else {
        None
    }
}

/// Human label for a degree under the given tuning (the web `noteName`).
pub fn note_name(t: &Tuning, degree: f64) -> String {
    if let Some(s) = sentinel(degree) {
        return s.into();
    }
    let divisions = t.divisions.max(1.0);
    if !t.is_scale() && (divisions - 12.0).abs() < 1e-9 {
        const PURE: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        let idx = degree.rem_euclid(12.0).round() as usize % 12;
        let oct = (degree / 12.0).floor() as i64;
        // Native tracker spelling: C-4 for naturals and C#4 for sharps.
        let base = PURE[idx];
        if base.len() == 1 {
            return format!("{base}-{oct}");
        }
        return format!("{base}{oct}");
    }
    let step = degree.rem_euclid(divisions);
    let oct = (degree / divisions).floor() as i64;
    let width = format!("{:.0}", (divisions - 1.0).max(0.0)).len();
    let step_text = if (step - step.round()).abs() < 1e-9 {
        format!("{:0width$}", step.round() as i64, width = width)
    } else {
        format!("{step:.3}")
    };
    format!("{step_text}.{oct}")
}

fn nearest_index(t: &Tuning, step: f64, cents_table: impl Iterator<Item = f64>) -> Option<usize> {
    let cents = cents_of(t, step);
    let period = t.period_cents.max(1e-9);
    let in_period = cents - (cents / period).floor() * period;
    let tolerance = (step_cents(t) / 3.0).min(20.0);
    let mut best = None;
    let mut best_gap = f64::INFINITY;
    for (i, target) in cents_table.enumerate() {
        let gap = (in_period - target).abs();
        if gap < best_gap {
            best_gap = gap;
            best = Some(i);
        }
    }
    best.filter(|_| best_gap <= tolerance)
}

pub fn nearest_degree_name<'a>(
    t: &Tuning,
    step: f64,
    table: &'a [DegreeName],
) -> Option<&'a DegreeName> {
    nearest_index(t, step, table.iter().map(|d| d.cents)).map(|i| &table[i])
}

pub fn maqam_degree(t: &Tuning, step: i64) -> Option<&'static MaqamDegree> {
    if t.is_scale() && (t.divisions - MAQAM_DEGREES.len() as f64).abs() < 1e-9 {
        return MAQAM_DEGREES.get(step.max(0) as usize);
    }
    let idx = nearest_index(
        t,
        step as f64,
        MAQAM_DEGREES.iter().map(|d| d.cents),
    )?;
    MAQAM_DEGREES.get(idx)
}

/// Degree written in the requested notation (the web `noteLabel`).
pub fn note_label(t: &Tuning, degree: f64, notation: Notation) -> String {
    if let Some(s) = sentinel(degree) {
        return s.into();
    }
    if notation == Notation::Names {
        return note_name(t, degree);
    }
    let divisions = t.divisions.max(1.0);
    let step_f = degree.rem_euclid(divisions);
    let step = step_f.round() as i64;
    let oct = (degree / divisions).floor() as i64;
    if notation == Notation::Glyph {
        if let Some(cell) = braille_step(step) {
            return format!("{cell}{oct}");
        }
    }
    if notation == Notation::Trigram && step < 64 {
        let upper = TRIGRAMS[((step >> 3) & 7) as usize];
        let lower = TRIGRAMS[(step & 7) as usize];
        return format!("{upper}{lower}{oct}");
    }
    if notation == Notation::Maqam {
        if let Some(d) = maqam_degree(t, step) {
            return format!("{}{oct}", d.label);
        }
    }
    if let Some(script) = script_table(notation) {
        if let Some(g) = usize::try_from(step).ok().and_then(|i| script.get(i)) {
            return format!("{}{oct}", g.glyph);
        }
    }
    if notation == Notation::Jianpu {
        if let Some(named) = nearest_degree_name(t, step as f64, JIANPU_NOTES) {
            return format!("{}/{oct}", named.label);
        }
    }
    if let Some(table) = named_table(notation) {
        if notation != Notation::Jianpu {
            if let Some(named) = nearest_degree_name(t, step as f64, table) {
                return format!("{}{oct}", named.label);
            }
        }
    }
    let width = ((divisions.max(1.0).log2() / 4.0).ceil() as usize).max(2);
    format!("{:0width$X}-{oct}", step, width = width)
}

const LETTER_STEPS: [(char, i64); 7] = [
    ('C', 0),
    ('D', 2),
    ('E', 4),
    ('F', 5),
    ('G', 7),
    ('A', 9),
    ('B', 11),
];

/// A typed pitch as a degree: a whole number, or a name in this tuning's plain
/// notation (`C-4` / `C#-4` in 12-EDO, `07.2` elsewhere). Ported from
/// `parseDegree` in `src/tuning.ts`.
pub fn parse_degree(t: &Tuning, text: &str) -> Option<f64> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    let int_like = {
        let body = s.strip_prefix('-').unwrap_or(s);
        !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
    };
    if int_like {
        return s.parse::<i64>().ok().map(|n| n as f64);
    }
    if !t.is_scale() && (t.divisions - 12.0).abs() < 1e-9 {
        let mut chars = s.chars().peekable();
        let letter = chars.next()?.to_ascii_uppercase();
        let base = LETTER_STEPS
            .iter()
            .find(|(c, _)| *c == letter)
            .map(|(_, v)| *v)?;
        let sharp = if matches!(chars.peek(), Some('#') | Some('\u{266F}')) {
            chars.next();
            1
        } else {
            0
        };
        if chars.peek() == Some(&'-') {
            chars.next();
        }
        let oct: i64 = chars.collect::<String>().parse().ok()?;
        return Some((oct * 12 + base + sharp) as f64);
    }
    let (step_text, oct_text) = s.split_once('.')?;
    if step_text.is_empty() || !step_text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let step: i64 = step_text.parse().ok()?;
    if (step as f64) >= t.divisions {
        return None;
    }
    let oct: i64 = oct_text.parse().ok()?;
    Some((oct as f64 * t.divisions + step as f64).round())
}

fn notation_chars(notation: Notation) -> usize {
    match notation {
        Notation::Cyrillic => 6,
        Notation::Maqam => 4,
        Notation::Chinese | Notation::Japanese | Notation::Korean | Notation::Inuit => 4,
        Notation::French
        | Notation::Spanish
        | Notation::Arabic
        | Notation::Farsi
        | Notation::Sargam
        | Notation::Jianpu => 5,
        _ => 0,
    }
}

/// Width in characters the note column needs for this tuning and notation.
pub fn note_chars(t: &Tuning, notation: Notation) -> usize {
    let base = if !t.is_scale() && (t.divisions - 12.0).abs() < 1e-9 {
        3
    } else {
        let digits = format!("{:.0}", (t.divisions - 1.0).max(0.0)).len();
        (digits + 3).max(3)
    };
    base.max(notation_chars(notation))
}

/// The note columns to draw for a list of notations, deduplicated, with the
/// default names column when the list is empty.
pub fn note_columns(t: &Tuning, notations: &[Notation]) -> Vec<NoteColumn> {
    let mut out: Vec<NoteColumn> = Vec::new();
    for &n in notations {
        if out.iter().any(|c| c.notation == n) {
            continue;
        }
        out.push(NoteColumn {
            notation: n,
            chars: note_chars(t, n),
        });
    }
    if out.is_empty() {
        out.push(NoteColumn {
            notation: Notation::Names,
            chars: note_chars(t, Notation::Names),
        });
    }
    out
}

/// One line describing a cell's pitch: label, note name beside it when the
/// notation is not names, Hz, cents above the root and the frequency ratio.
pub fn degree_info(t: &Tuning, degree: f64, notation: Notation) -> String {
    let label = note_label(t, degree, notation);
    if degree < 0.0 {
        return label;
    }
    let named = note_name(t, degree);
    let hz = hz_of(t, degree);
    let cents = cents_of(t, degree);
    let mut shown = label.clone();
    if notation == Notation::Maqam {
        let step = degree.rem_euclid(t.divisions.max(1.0)).round() as i64;
        if let Some(ar) = maqam_degree(t, step) {
            shown = format!("{} {}", ar.arabic, label);
        }
    }
    let head = if shown == named {
        shown
    } else {
        format!("{shown} = {named}")
    };
    let sign = if cents < 0.0 { "" } else { "+" };
    format!(
        "{head} \u{b7} {hz:.2} Hz \u{b7} {sign}{cents:.1}\u{a2} \u{b7} \u{d7}{:.4}",
        hz / t.root_hz
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::edotuning;

    fn ed(n: f64) -> Tuning {
        edotuning(n)
    }

    fn one_code_point(name: &str, glyph: char) {
        assert_eq!(glyph.to_string().chars().count(), 1, "{name} is one code point");
    }

    #[test]
    fn script_tables_have_the_right_shape_and_unique_entries() {
        assert_eq!(RUNIC_ALPHABET.len(), 24);
        assert_eq!(OGHAM_ALPHABET.len(), 20);
        assert_eq!(GOTHIC_ALPHABET.len(), 25);
        assert_eq!(COPTIC_ALPHABET.len(), 32);
        assert_eq!(OLD_HUNGARIAN_ALPHABET.len(), 51);
        for (table_name, table) in [
            ("Runic", RUNIC_ALPHABET),
            ("Ogham", OGHAM_ALPHABET),
            ("Gothic", GOTHIC_ALPHABET),
            ("Coptic", COPTIC_ALPHABET),
            ("Old Hungarian", OLD_HUNGARIAN_ALPHABET),
        ] {
            for entry in table {
                one_code_point(table_name, entry.glyph);
            }
            for i in 0..table.len() {
                for j in i + 1..table.len() {
                    assert_ne!(table[i].glyph, table[j].glyph, "{table_name} duplicate glyph");
                    assert_ne!(table[i].name, table[j].name, "{table_name} duplicate name");
                }
            }
        }
    }

    #[test]
    fn script_labels_follow_the_tables_and_fall_back_to_hex() {
        let t12 = ed(12.0);
        let t20 = ed(20.0);
        let t24 = ed(24.0);
        let t25 = ed(25.0);
        let t26 = ed(26.0);
        let t31 = ed(31.0);
        let t32 = ed(32.0);
        let t41 = ed(41.0);
        let t51 = ed(51.0);
        let t52 = ed(52.0);
        assert_eq!(note_label(&t12, 0.0, Notation::Runic), "\u{16A0}0");
        assert_eq!(note_label(&t12, 11.0, Notation::Runic), "\u{16C3}0");
        assert_eq!(note_label(&t12, 12.0, Notation::Runic), "\u{16A0}1");
        assert_eq!(note_label(&t24, 23.0, Notation::Runic), "\u{16DF}0");
        assert_eq!(note_label(&t31, 24.0, Notation::Runic), "18-0");
        assert_eq!(note_label(&t12, 0.0, Notation::Ogham), "\u{1681}0");
        assert_eq!(note_label(&t20, 19.0, Notation::Ogham), "\u{1694}0");
        assert_eq!(note_label(&t24, 20.0, Notation::Ogham), "14-0");
        assert_eq!(note_label(&t12, 0.0, Notation::Gothic), "\u{10330}0");
        assert_eq!(note_label(&t25, 24.0, Notation::Gothic), "\u{10349}0");
        assert_eq!(note_label(&t26, 25.0, Notation::Gothic), "19-0");
        assert_eq!(note_label(&t12, 0.0, Notation::Coptic), "\u{2C80}0");
        assert_eq!(COPTIC_ALPHABET[11].name, "Laula");
        assert_eq!(COPTIC_ALPHABET[25].name, "Shai");
        assert_eq!(COPTIC_ALPHABET[31].name, "Dei");
        assert_eq!(note_label(&t32, 31.0, Notation::Coptic), "\u{3EE}0");
        assert_eq!(note_label(&t41, 32.0, Notation::Coptic), "20-0");
        assert_eq!(note_label(&t12, 0.0, Notation::OldHungarian), "\u{10C80}0");
        assert_eq!(note_label(&t51, 50.0, Notation::OldHungarian), "\u{10CB2}0");
        assert_eq!(note_label(&t52, 51.0, Notation::OldHungarian), "33-0");
    }

    #[test]
    fn sargam_and_jianpu_labels_match_the_web_checks() {
        let t12 = ed(12.0);
        let t24 = ed(24.0);
        assert_eq!(SARGAM_NOTES.len(), 12);
        assert_eq!(note_label(&t12, 0.0, Notation::Sargam), "Sa0");
        assert_eq!(note_label(&t12, 1.0, Notation::Sargam), "re0");
        assert_eq!(note_label(&t12, 6.0, Notation::Sargam), "Ma'0");
        assert_eq!(note_label(&t12, 12.0, Notation::Sargam), "Sa1");
        assert_eq!(note_label(&t24, 1.0, Notation::Sargam), "01-0");
        assert_eq!(note_label(&t24, 2.0, Notation::Sargam), "re0");
        assert_eq!(JIANPU_NOTES.len(), 12);
        assert_eq!(note_label(&t12, 0.0, Notation::Jianpu), "1/0");
        assert_eq!(note_label(&t12, 1.0, Notation::Jianpu), "\u{266F}1/0");
        assert_eq!(note_label(&t12, 11.0, Notation::Jianpu), "7/0");
        assert_eq!(note_label(&t12, 12.0, Notation::Jianpu), "1/1");
        assert_eq!(note_label(&t24, 1.0, Notation::Jianpu), "01-0");
        assert_eq!(note_label(&t24, 2.0, Notation::Jianpu), "\u{266F}1/0");
    }

    #[test]
    fn widths_and_columns_follow_the_web_rules() {
        let t12 = ed(12.0);
        for notation in [
            Notation::Runic,
            Notation::Ogham,
            Notation::OldHungarian,
            Notation::Coptic,
            Notation::Gothic,
        ] {
            assert_eq!(note_chars(&t12, notation), 3);
        }
        assert_eq!(note_chars(&t12, Notation::Sargam), 5);
        assert_eq!(note_chars(&t12, Notation::Jianpu), 5);
        let cols = note_columns(&t12, &[Notation::Sargam, Notation::Jianpu, Notation::Sargam]);
        let text: Vec<String> = cols
            .iter()
            .map(|c| format!("{}:{}", c.notation.id(), c.chars))
            .collect();
        assert_eq!(text.join(","), "sargam:5,jianpu:5");
        assert_eq!(note_columns(&t12, &[])[0].notation, Notation::Names);
    }

    #[test]
    fn glyph_hex_trigram_and_plain_names_work_in_12_and_31() {
        let t12 = ed(12.0);
        let t31 = ed(31.0);
        assert_eq!(note_label(&t12, 0.0, Notation::Names), "C-0");
        assert_eq!(note_label(&t12, 3.0, Notation::Names), "D#0");
        assert_eq!(note_label(&t12, 60.0, Notation::Names), "C-5");
        assert_eq!(note_label(&t31, 0.0, Notation::Names), "00.0");
        assert_eq!(note_label(&t31, 17.0, Notation::Names), "17.0");
        assert_eq!(note_label(&t12, 0.0, Notation::Glyph), "\u{2801}0");
        assert_eq!(note_label(&t31, 30.0, Notation::Glyph), "\u{281F}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Hex), "00-0");
        assert_eq!(note_label(&t12, 0.0, Notation::Trigram), "\u{2630}\u{2630}0");
        assert_eq!(note_label(&t12, 7.0, Notation::Trigram), "\u{2630}\u{2637}0");
        assert_eq!(note_label(&t12, 8.0, Notation::Trigram), "\u{2631}\u{2630}0");
        let t64 = ed(64.0);
        assert_eq!(note_label(&t64, 63.0, Notation::Trigram), "\u{2637}\u{2637}0");
        // In 12-EDO step 63 wraps to step 3 of octave 5.
        assert_eq!(note_label(&t12, 63.0, Notation::Trigram), "\u{2630}\u{2633}5");
        let mut t65 = ed(64.0);
        t65.kind = "scale".into();
        t65.divisions = 65.0;
        t65.steps = Some(crate::tuning::equal_steps(65.0, 1200.0));
        assert_eq!(note_label(&t65, 64.0, Notation::Trigram), "40-0");
        assert_eq!(note_label(&t12, -1.0, Notation::Runic), "OFF");
        assert_eq!(note_label(&t12, -2.0, Notation::Sargam), "CUT");
    }

    #[test]
    fn named_tables_name_their_pitches_and_leave_off_grid_steps_numeric() {
        let t12 = ed(12.0);
        let t24 = ed(24.0);
        assert_eq!(note_label(&t12, 0.0, Notation::Cyrillic), "\u{414}\u{41E}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Chinese), "\u{593E}\u{9418}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Japanese), "\u{795E}\u{4ED9}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Korean), "\u{B0A8}\u{B824}0");
        assert_eq!(note_label(&t12, 0.0, Notation::French), "Do0");
        assert_eq!(note_label(&t12, 1.0, Notation::French), "Do\u{266F}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Spanish), "Do0");
        assert_eq!(note_label(&t12, 0.0, Notation::Arabic), "\u{62F}\u{648}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Farsi), "\u{62F}\u{648}0");
        assert_eq!(note_label(&t12, 0.0, Notation::Inuit), "\u{1450}0");
        assert_eq!(note_label(&t24, 1.0, Notation::Inuit), "01-0");
        assert_eq!(note_label(&t12, 6.0, Notation::Sargam), "Ma'0");
    }

    #[test]
    fn maqam_names_by_position_in_a_maqam_scale_and_by_pitch_elsewhere() {
        let rast = crate::tuning::maqam_tuning(&crate::tuning::MAQAMAT[0], crate::tuning::C0_HZ);
        for (step, label) in ["RST", "DUK", "SIK", "JAH", "NAW", "HUS", "AWJ"].iter().enumerate() {
            assert_eq!(note_label(&rast, step as f64, Notation::Maqam), format!("{label}0"));
        }
        let t12 = ed(12.0);
        assert_eq!(note_label(&t12, 0.0, Notation::Maqam), "RST0");
        assert_eq!(note_label(&t12, 4.0, Notation::Maqam), "04-0");
        assert_eq!(note_label(&t12, 5.0, Notation::Maqam), "JAH0");
        let t24 = ed(24.0);
        assert_eq!(note_label(&t24, 7.0, Notation::Maqam), "SIK0");
    }

    #[test]
    fn parse_degree_reads_integers_names_and_step_pairs() {
        let t12 = ed(12.0);
        let t31 = ed(31.0);
        assert_eq!(parse_degree(&t12, "60"), Some(60.0));
        assert_eq!(parse_degree(&t12, "-3"), Some(-3.0));
        assert_eq!(parse_degree(&t12, "C-4"), Some(48.0));
        assert_eq!(parse_degree(&t12, "C#4"), Some(49.0));
        assert_eq!(parse_degree(&t12, "C#-4"), Some(49.0));
        assert_eq!(parse_degree(&t12, "Db-4"), None);
        assert_eq!(parse_degree(&t12, "A-4"), Some(57.0));
        assert_eq!(parse_degree(&t31, "07.2"), Some(69.0));
        assert_eq!(parse_degree(&t31, "7.2"), Some(69.0));
        assert_eq!(parse_degree(&t31, "31.0"), None);
        assert_eq!(parse_degree(&t12, "nope"), None);
    }

    #[test]
    fn degree_info_reports_name_hz_cents_and_ratio() {
        let t12 = ed(12.0);
        let info = degree_info(&t12, 57.0, Notation::Names);
        assert_eq!(info, "A-4 \u{b7} 440.00 Hz \u{b7} +5700.0\u{a2} \u{b7} \u{d7}26.9087");
        let alt = degree_info(&t12, 48.0, Notation::Sargam);
        assert_eq!(alt, "Sa4 = C-4 \u{b7} 261.63 Hz \u{b7} +4800.0\u{a2} \u{b7} \u{d7}16.0000");
        assert_eq!(degree_info(&t12, -1.0, Notation::Runic), "OFF");
    }
}
